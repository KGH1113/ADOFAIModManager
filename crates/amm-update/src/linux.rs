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

fn askpass(zenity: bool, kdialog: bool) -> Result<&'static str> {
    // sudo owns the password pipe and supplies a localized prompt. No
    // password is stored in the app, passed as an argument or logged.
    match (zenity, kdialog) {
        (true, _) => Ok("#!/bin/sh\nexec /usr/bin/zenity --password\n"),
        (_, true) => Ok("#!/bin/sh\nexec /usr/bin/kdialog --password \"$1\"\n"),
        _ => Err(Error::Permission(
            "no graphical authentication helper".into(),
        )),
    }
}

#[cfg(target_os = "linux")]
pub(super) fn install(package: LinuxPackage, file: &Path) -> Result<()> {
    run_install(package, file, Command::status, || {
        askpass(
            Path::new("/usr/bin/zenity").is_file(),
            Path::new("/usr/bin/kdialog").is_file(),
        )
    })
}

#[cfg(unix)]
fn run_install(
    package: LinuxPackage,
    file: &Path,
    mut run: impl FnMut(&mut Command) -> std::io::Result<std::process::ExitStatus>,
    prompt: impl FnOnce() -> Result<&'static str>,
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
                        askpass(true, false).unwrap()
                    );
                    assert_eq!(
                        helper.metadata().unwrap().permissions().mode() & 0o777,
                        0o700
                    );
                    Ok(ExitStatus::from_raw(0))
                },
                || askpass(true, false),
            );
            assert_eq!(result.is_ok(), success);
            assert_eq!(calls, expected_calls);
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
        assert!(askpass(true, true).unwrap().contains("zenity --password"));
        assert!(
            askpass(false, true)
                .unwrap()
                .contains("kdialog --password \"$1\"")
        );
        assert!(askpass(false, false).is_err());
    }
}
