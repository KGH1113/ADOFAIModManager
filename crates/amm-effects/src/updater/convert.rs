//! gpui-updater's types to the domain's, and the version the app runs.
use amm_domain::app_update as domain;

pub fn version(version: &gpui_updater::Version) -> domain::Version {
    let text = version.to_string();
    let numbers = format!("{}.{}.{}", version.major, version.minor, version.patch);
    domain::Version {
        major: version.major,
        minor: version.minor,
        patch: version.patch,
        rest: text.strip_prefix(&numbers).unwrap_or_default().into(),
    }
}

fn kind(kind: gpui_updater::ErrorKind) -> domain::ErrorKind {
    use gpui_updater::ErrorKind as K;
    match kind {
        K::Network => domain::ErrorKind::Network,
        K::Metadata => domain::ErrorKind::Metadata,
        K::Verification => domain::ErrorKind::Verification,
        K::Location => domain::ErrorKind::Location,
        K::Permission => domain::ErrorKind::Permission,
        K::Install => domain::ErrorKind::Install,
        K::Unsupported => domain::ErrorKind::Unsupported,
        K::Cancelled => domain::ErrorKind::Cancelled,
        _ => domain::ErrorKind::Other,
    }
}

pub fn error(error: &gpui_updater::UpdateError) -> domain::UpdateError {
    domain::UpdateError::new(kind(error.kind()), error.message())
}

pub fn status(status: &gpui_updater::UpdateStatus) -> domain::UpdateStatus {
    use gpui_updater::UpdateStatus as S;
    match status {
        S::Checking => domain::UpdateStatus::Checking,
        S::UpToDate => domain::UpdateStatus::UpToDate,
        S::Available(v) => domain::UpdateStatus::Available(version(v)),
        S::Downloading { downloaded, total } => domain::UpdateStatus::Downloading {
            downloaded: *downloaded,
            total: *total,
        },
        S::Installing => domain::UpdateStatus::Installing,
        S::Staged(v) => domain::UpdateStatus::Staged(version(v)),
        S::Errored(e) => domain::UpdateStatus::Errored(error(e)),
        _ => domain::UpdateStatus::Idle,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_statuses_cross_over_unchanged() {
        for text in ["0.3.2", "1.0.0-beta.1", "2.10.3+build.7", "1.2.3-rc.1+x"] {
            let v: gpui_updater::Version = text.parse().unwrap();
            let d = version(&v);
            assert_eq!(d.to_string(), text);
            assert_eq!(d, text.parse().unwrap());
        }
        let cancelled = gpui_updater::UpdateError::from(gpui_updater::Error::Cancelled);
        assert_eq!(error(&cancelled).kind(), domain::ErrorKind::Cancelled);
        assert_eq!(
            status(&gpui_updater::UpdateStatus::Downloading {
                downloaded: 5,
                total: None
            }),
            domain::UpdateStatus::Downloading {
                downloaded: 5,
                total: None
            }
        );
        assert_eq!(
            status(&gpui_updater::UpdateStatus::Staged(
                "0.4.0".parse().unwrap()
            )),
            domain::UpdateStatus::Staged(domain::Version::new(0, 4, 0))
        );
    }
}
