//! Package manager prototype. The package has already passed the engine's
//! signature, version, size and checksum checks before this runs.
use super::LinuxPackage;
use gpui_updater::{Error, Result};
use std::path::Path;
use std::process::Command;

fn installer(package: LinuxPackage) -> (&'static str, &'static str) {
    match package {
        LinuxPackage::Deb => ("/usr/bin/dpkg", "-i"),
        LinuxPackage::Rpm => ("/usr/bin/rpm", "-U"),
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
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    match pkexec(package, file).status() {
        Ok(status) if status.success() => return Ok(()),
        // Do not turn a cancelled prompt or a dpkg/rpm error into a second installation.
        Ok(status) if status.code() == Some(126) => return Err(Error::Cancelled),
        Ok(status) if status.code() != Some(127) => return Err(Error::Install(status.to_string())),
        _ => {}
    }
    let script = askpass(
        Path::new("/usr/bin/zenity").is_file(),
        Path::new("/usr/bin/kdialog").is_file(),
    )?;
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let helper = dir.path().join("askpass");
    fs::write(&helper, script)?;
    fs::set_permissions(&helper, fs::Permissions::from_mode(0o700))?;
    let status = sudo(package, file, &helper).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Install(status.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
