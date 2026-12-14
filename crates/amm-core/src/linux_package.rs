//! Chooses which package to recommend to AppImage users who need to reinstall.

/// Reads the host distribution. Image-based systems (Silverblue, Bazzite, ...)
/// cannot install a package file with `rpm -U`, so they get no recommendation.
#[cfg(target_os = "linux")]
pub fn recommended() -> Option<&'static str> {
    if std::path::Path::new("/run/ostree-booted").exists() {
        return None;
    }
    recommended_for(&std::fs::read_to_string("/etc/os-release").ok()?)
}

fn recommended_for(os_release: &str) -> Option<&'static str> {
    let ids: Vec<&str> = os_release
        .lines()
        .filter_map(|line| line.strip_prefix("ID=").or(line.strip_prefix("ID_LIKE=")))
        .flat_map(|value| value.trim_matches(['"', '\'']).split_whitespace())
        .collect();
    let any = |names: &[&str]| ids.iter().any(|id| names.contains(id));
    if any(&["debian", "ubuntu"]) {
        Some("deb")
    } else if any(&["fedora", "rhel", "centos", "suse", "opensuse"]) {
        Some("rpm")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::recommended_for;

    #[test]
    fn follows_the_distribution_family() {
        let cases = [
            ("ID=ubuntu\nID_LIKE=debian\n", Some("deb")),
            ("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n", Some("deb")),
            ("ID=debian\n", Some("deb")),
            ("ID=fedora\nVERSION_ID=44\n", Some("rpm")),
            (
                "ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n",
                Some("rpm"),
            ),
            ("ID=nobara\nID_LIKE=\"rhel centos fedora\"\n", Some("rpm")),
            ("ID=steamos\nID_LIKE=arch\n", None),
            ("ID=arch\n", None),
            ("", None),
        ];
        for (os_release, expected) in cases {
            assert_eq!(recommended_for(os_release), expected, "{os_release}");
        }
    }

    #[test]
    fn ignores_keys_that_only_end_in_id() {
        assert_eq!(
            recommended_for("VERSION_ID=ubuntu\nBUILD_ID=fedora\n"),
            None
        );
    }
}
