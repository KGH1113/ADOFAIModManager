//! Linux package detection and installation. The package has already passed the engine's
//! signature, version, size and checksum checks before this runs.
use super::LinuxPackage;
use gpui_updater::{Error, Result};
use std::path::Path;
use std::process::Command;

impl LinuxPackage {
    fn from_marker(marker: &str) -> Option<Self> {
        match marker.trim() {
            "deb" => Some(Self::Deb),
            "rpm" => Some(Self::Rpm),
            "appimage" => Some(Self::AppImage),
            _ => None,
        }
    }

    #[cfg(target_os = "linux")]
    pub fn mounted_appimage() -> bool {
        // The updater validates APPIMAGE and checks the executable is inside APPDIR.
        matches!((gpui_updater::current_install_root(), std::env::current_exe()),
            (Ok(root), Ok(exe)) if root != exe)
    }

    #[cfg(target_os = "linux")]
    pub fn detect() -> Option<Self> {
        let exe = std::env::current_exe().ok()?;
        let marker = exe
            .parent()?
            .join("../lib/ADOFAI Mod Manager/install-format");
        if let Ok(value) = std::fs::read_to_string(marker) {
            return Self::from_marker(&value);
        }
        if Self::mounted_appimage() {
            // Old Tauri images predate the marker and use the migration screen.
            return None;
        }
        [
            ("/usr/bin/dpkg-query", "-S", Self::Deb),
            ("/usr/bin/rpm", "-qf", Self::Rpm),
        ]
        .into_iter()
        .find_map(|(cmd, flag, package)| {
            Command::new(cmd)
                .arg(flag)
                .arg(&exe)
                .output()
                .is_ok_and(|out| out.status.success())
                .then_some(package)
        })
    }
}

#[test]
fn package_markers_are_explicit() {
    assert_eq!(LinuxPackage::from_marker("deb\n"), Some(LinuxPackage::Deb));
    assert_eq!(LinuxPackage::from_marker("rpm"), Some(LinuxPackage::Rpm));
    assert_eq!(
        LinuxPackage::from_marker("appimage"),
        Some(LinuxPackage::AppImage)
    );
    assert_eq!(LinuxPackage::from_marker("unknown"), None);
}

fn installer(package: LinuxPackage) -> (&'static str, &'static str) {
    match package {
        LinuxPackage::Deb => ("/usr/bin/dpkg", "-i"),
        LinuxPackage::Rpm => ("/usr/bin/rpm", "-U"),
        LinuxPackage::AppImage => unreachable!("AppImage uses the native updater"),
    }
}

fn pkexec(package: LinuxPackage, file: &Path) -> Command {
    let (program, flag) = installer(package);
    let mut command = Command::new("/usr/bin/pkexec");
    command.args([program, flag]).arg(file);
    command
}

fn sudo(package: LinuxPackage, file: &Path, helper: &Path) -> Command {
    let (program, flag) = installer(package);
    let mut command = Command::new("/usr/bin/sudo");
    command
        .env("SUDO_ASKPASS", helper)
        .args(["-A", "--", program, flag])
        .arg(file);
    command
}

fn askpass(zenity: bool, kdialog: bool, purpose: &str) -> Result<String> {
    // Only the translated description enters the script. The dialog writes
    // directly to sudo's password pipe, never to AMM.
    let description = purpose.replace('\'', "'\\''");
    let title = "--title 'ADOFAI Mod Manager'";
    let command = match (zenity, kdialog) {
        // Zenity's password form has a fixed label. A masked entry accepts text.
        (true, _) => format!("/usr/bin/zenity --entry --hide-text {title} --text '{description}'"),
        (_, true) => format!("/usr/bin/kdialog {title} --password '{description}'"),
        _ => {
            return Err(Error::Permission(
                "no graphical authentication helper".into(),
            ));
        }
    };
    // Zenity and KDialog return 1 when dismissed. sudo also exits with 1
    // after bad passwords, so distinguish the two inside this private stage.
    Ok(format!(
        "#!/bin/sh\n{command}\nstatus=$?\nif [ \"$status\" -eq 1 ]; then : > \"${{0%/*}}/cancelled\"; fi\nexit \"$status\"\n"
    ))
}

#[cfg(target_os = "linux")]
pub(super) fn install(package: LinuxPackage, file: &Path, language: &str) -> Result<()> {
    run_install(package, file, Command::status, || {
        askpass(
            Path::new("/usr/bin/zenity").is_file(),
            Path::new("/usr/bin/kdialog").is_file(),
            &amm_domain::i18n::Locale::new(language, amm_effects::os::system_locale().as_deref())
                .t("updates.installPassword"),
        )
    })
}

#[cfg(unix)]
fn run_install(
    package: LinuxPackage,
    file: &Path,
    mut run: impl FnMut(&mut Command) -> std::io::Result<std::process::ExitStatus>,
    prompt: impl FnOnce() -> Result<String>,
) -> Result<()> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    match run(&mut pkexec(package, file)) {
        Ok(status) if status.success() => return Ok(()),
        // Do not turn a cancelled prompt or a dpkg/rpm error into a second installation.
        Ok(status) if status.code() == Some(126) => return Err(Error::Cancelled),
        Ok(status) if status.code() != Some(127) => return Err(Error::Install(status.to_string())),
        _ => {}
    }
    let script = prompt()?;
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let helper = dir.path().join("askpass");
    fs::write(&helper, script)?;
    fs::set_permissions(&helper, fs::Permissions::from_mode(0o700))?;
    let status = run(&mut sudo(package, file, &helper))?;
    if status.success() {
        Ok(())
    } else if dir.path().join("cancelled").is_file() {
        Err(Error::Cancelled)
    } else {
        Err(Error::Install(status.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn only_missing_pkexec_or_unavailable_authentication_triggers_sudo() {
        use std::os::unix::{fs::PermissionsExt, process::ExitStatusExt};
        use std::process::ExitStatus;

        for (first, expected_calls, success) in [
            (Some(0), 1, true),
            (Some(126), 1, false),
            (Some(1), 1, false),
            (Some(127), 2, true),
            (None, 2, true),
        ] {
            let mut calls = 0;
            let result = run_install(
                LinuxPackage::Rpm,
                Path::new("/tmp/test.rpm"),
                |command| {
                    calls += 1;
                    if calls == 1 {
                        assert_eq!(command.get_program(), "/usr/bin/pkexec");
                        return first
                            .map(|code| ExitStatus::from_raw(code << 8))
                            .ok_or_else(|| std::io::ErrorKind::NotFound.into());
                    }
                    assert_eq!(command.get_program(), "/usr/bin/sudo");
                    let helper = Path::new(command.get_envs().next().unwrap().1.unwrap());
                    assert_eq!(
                        std::fs::read_to_string(helper).unwrap(),
                        askpass(true, false, "Install").unwrap()
                    );
                    assert_eq!(
                        helper.metadata().unwrap().permissions().mode() & 0o777,
                        0o700
                    );
                    Ok(ExitStatus::from_raw(0))
                },
                || askpass(true, false, "Install"),
            );
            assert_eq!(result.is_ok(), success);
            assert_eq!(matches!(result, Err(Error::Cancelled)), first == Some(126));
            assert_eq!(calls, expected_calls);
        }
    }

    #[cfg(unix)]
    #[test]
    fn only_a_dismissed_dialog_turns_failed_sudo_into_cancellation() {
        use std::os::unix::process::ExitStatusExt;
        use std::process::ExitStatus;

        // A submitted dialog exits 0 regardless of whether sudo accepts it.
        // Simulate only the exit codes. No real dialog or sudo is invoked.
        for (responses, cancelled) in [
            (&[1][..], true),
            (&[0, 0, 1], true),
            (&[0, 0, 0], false),
            (&[255], false),
        ] {
            let mut stage = None;
            let result = run_install(
                LinuxPackage::Deb,
                Path::new("/tmp/test.deb"),
                |command| {
                    if command.get_program() == "/usr/bin/pkexec" {
                        return Err(std::io::ErrorKind::NotFound.into());
                    }
                    let helper = Path::new(command.get_envs().next().unwrap().1.unwrap());
                    stage = Some(helper.parent().unwrap().to_owned());
                    for &status in responses {
                        let response = Command::new("/bin/sh")
                            .arg(helper)
                            .arg(status.to_string())
                            .status()?;
                        assert_eq!(response.code(), Some(status));
                    }
                    Ok(ExitStatus::from_raw(1 << 8))
                },
                || {
                    Ok(askpass(true, false, "Install")?
                        .replace("/usr/bin/zenity", "/bin/sh -c 'exit \"$1\"' test \"$1\""))
                },
            );
            assert!(!stage.unwrap().exists());
            if cancelled {
                assert!(matches!(result, Err(Error::Cancelled)));
            } else {
                assert!(matches!(result, Err(Error::Install(_))));
            }
        }
    }

    #[test]
    fn commands_use_fixed_executables_and_pass_paths_verbatim() {
        let path = Path::new("/tmp/a b/$file");
        let helper = Path::new("/tmp/helper");
        for (package, tool, flag) in [
            (LinuxPackage::Deb, "/usr/bin/dpkg", "-i"),
            (LinuxPackage::Rpm, "/usr/bin/rpm", "-U"),
        ] {
            let command = pkexec(package, path);
            assert_eq!(command.get_program(), "/usr/bin/pkexec");
            assert_eq!(
                command.get_args().collect::<Vec<_>>(),
                [tool, flag, "/tmp/a b/$file"]
            );
            let command = sudo(package, path, helper);
            assert_eq!(command.get_program(), "/usr/bin/sudo");
            assert_eq!(
                command.get_args().collect::<Vec<_>>(),
                ["-A", "--", tool, flag, "/tmp/a b/$file"]
            );
            assert_eq!(
                command.get_envs().next().unwrap().1,
                Some(helper.as_os_str())
            );
        }
    }

    #[test]
    fn askpass_prefers_zenity_then_kdialog_or_fails_closed() {
        let zenity = askpass(true, true, "Install").unwrap();
        assert!(
            zenity.contains(
                "zenity --entry --hide-text --title 'ADOFAI Mod Manager' --text 'Install'"
            )
        );
        let kde = askpass(false, true, "Install").unwrap();
        assert!(kde.contains("kdialog --title 'ADOFAI Mod Manager' --password 'Install'"));
        assert!(askpass(false, false, "Install").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn translated_text_is_one_literal_argument_in_both_dialogs() {
        let purpose = "L'installation de $(echo update) coûte $1";
        for zenity in [true, false] {
            let script = askpass(zenity, true, purpose)
                .unwrap()
                .replace("/usr/bin/zenity", "printf '%s\\n'")
                .replace("/usr/bin/kdialog", "printf '%s\\n'");
            let out = Command::new("/bin/sh")
                .args(["-c", &script])
                .output()
                .unwrap();
            assert!(out.status.success());
            let args = String::from_utf8(out.stdout).unwrap();
            assert_eq!(args.lines().last(), Some(purpose));
            assert_eq!(
                args.lines().filter(|s| *s == "ADOFAI Mod Manager").count(),
                1
            );
        }
    }
}
