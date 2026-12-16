use super::{
    LinuxPackage,
    cache::{self, Cache},
};
use gpui::{App, AsyncApp};
use gpui_updater::{
    CancelToken, CodeSigning, DriverEvent, DriverEvents, EngineConfig, Error, HttpOptions, Release,
    Result, StaticManifestSource, UpdateDriver, UpdateEngine, Verification, Version,
    VersionBinding, verify,
};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

pub const MANIFEST_URL: &str =
    "https://github.com/KGH1113/ADOFAIModManager/releases/latest/download/gpui.json";
pub const PUBLIC_KEY: &str = "RWTHl3u3FjNwYY2/zmmB1fc5ds9TBMb4wLW2K6G3i9IMkq3neqj+B0RR";

#[derive(Clone)]
pub(super) struct Channel {
    url: String,
    key: String,
    format: &'static str,
    linux: Option<LinuxPackage>,
}

fn format_for(os: &str, arch: &str, linux: Option<LinuxPackage>) -> Option<&'static str> {
    match (os, arch, linux) {
        ("macos", "aarch64" | "x86_64", _) => Some("dmg"),
        ("windows", "x86_64", _) => Some("nsis"),
        ("linux", "x86_64", Some(LinuxPackage::Deb)) => Some("deb"),
        ("linux", "x86_64", Some(LinuxPackage::Rpm)) => Some("rpm"),
        ("linux", "x86_64", Some(LinuxPackage::AppImage)) => Some("appimage"),
        _ => None,
    }
}

#[cfg(any(feature = "test-updates", test))]
fn is_loopback(url: &str) -> bool {
    url.strip_prefix("http://")
        .and_then(|url| url.split_once('/'))
        .and_then(|(authority, _)| authority.parse::<std::net::SocketAddr>().ok())
        .is_some_and(|addr| addr.ip().is_loopback())
}

impl Channel {
    pub(super) fn needs_admin(&self) -> bool {
        matches!(self.format, "deb" | "rpm") && self.linux.is_some()
    }
    pub(super) fn for_build(linux: Option<LinuxPackage>) -> Option<Self> {
        let format = format_for(std::env::consts::OS, std::env::consts::ARCH, linux)?;
        #[cfg(feature = "test-updates")]
        {
            let url = std::env::var("AMM_UPDATE_MANIFEST_URL").ok()?;
            let key = std::env::var("AMM_UPDATE_PUBKEY").ok()?;
            (is_loopback(&url) && !key.is_empty() && key != PUBLIC_KEY).then_some(Self {
                url,
                key,
                format,
                linux,
            })
        }
        #[cfg(not(feature = "test-updates"))]
        (!cfg!(debug_assertions)).then(|| Self {
            url: MANIFEST_URL.into(),
            key: PUBLIC_KEY.into(),
            format,
            linux,
        })
    }

    fn engine(
        &self,
        version: Version,
        dir: &tempfile::TempDir,
    ) -> UpdateEngine<StaticManifestSource> {
        let http = if cfg!(feature = "test-updates") {
            HttpOptions::new().no_proxy()
        } else {
            HttpOptions::new()
        };
        let source = StaticManifestSource::new(&self.url)
            .http(http.clone())
            .os(std::env::consts::OS)
            .arch(std::env::consts::ARCH)
            .format(self.format)
            .minisign_public_key(&self.key);
        let config = self.config(version, dir, http);
        // The package manager (or NSIS), not the app, writes to the final
        // destination. Probe write access only to our private staging area.
        let config = if self.needs_admin() || self.format == "nsis" {
            config.install_root(dir.path().join("package"))
        } else {
            config
        };
        UpdateEngine::new(source, config)
    }

    fn config(&self, version: Version, dir: &tempfile::TempDir, http: HttpOptions) -> EngineConfig {
        EngineConfig::new(version)
            .http(http)
            .download_dir(dir.path().join("download"))
            .minisign_public_key(&self.key)
            .verification(Verification::Strict)
            .version_binding(VersionBinding::Required)
            .code_signing(CodeSigning::Off)
    }

    fn validate(&self, release: &Release) -> Result<()> {
        if !asset_matches(self.format, &release.asset.name)
            || release.asset.size == 0
            || release.signature.is_none()
            || release.sha256.is_none()
        {
            return Err(Error::Parse("invalid update asset metadata".into()));
        }
        #[cfg(feature = "test-updates")]
        if !is_loopback(&release.asset.url) {
            return Err(Error::InsecureUrl(release.asset.url.clone()));
        }
        Ok(())
    }
}

fn asset_matches(format: &str, name: &str) -> bool {
    // Cache seeding and the engine must agree on one plain file name.
    if name.contains(['/', '\\', ':', '\0']) {
        return false;
    }
    match format {
        "nsis" => name.ends_with("-setup.exe"),
        "appimage" => name.ends_with(".AppImage"),
        "dmg" | "deb" | "rpm" => name.ends_with(&format!(".{format}")),
        _ => false,
    }
}

struct Job {
    channel: Channel,
    engine: UpdateEngine<StaticManifestSource>,
    cache_dir: Option<std::path::PathBuf>,
    cancel: CancelToken,
    #[cfg(windows)]
    verified: OnceLock<crate::updater::windows::Verified>,
    #[cfg(not(windows))]
    verified: OnceLock<gpui_updater::Artifact>,
    _dir: tempfile::TempDir,
}

impl Job {
    fn cache(&self) -> Option<Cache> {
        Cache::open(self.cache_dir.as_deref()?).ok()
    }

    fn fetch(&self, release: &Release, progress: impl FnMut(u64, Option<u64>)) -> Result<()> {
        self.channel.validate(release)?;
        if self.cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        #[cfg(windows)]
        let guard = crate::updater::windows::begin_download(self._dir.path())?;
        let cache = self.cache();
        if let Some(cache) = &cache {
            let _ = cache.seed(release, self._dir.path());
        }
        // The configured download_dir enables upstream reuse. Only the
        // engine may accept the candidate or replace it via a full GET.
        let artifact = self
            .engine
            .download_cancellable(release, &self.cancel, progress)
            .inspect_err(|error| {
                if let Some(cache) = &cache
                    && !self.cancel.is_cancelled()
                    && !matches!(
                        error.kind(),
                        gpui_updater::ErrorKind::Permission | gpui_updater::ErrorKind::Location
                    )
                {
                    cache.remove(&release.version);
                }
            })?;
        #[cfg(windows)]
        let artifact =
            crate::updater::windows::stage_verified(self._dir.path(), artifact.path(), guard)?;
        if let Some(cache) = cache
            && !self.cancel.is_cancelled()
            && cache.publish(&release.version, artifact.as_ref()).is_err()
        {
            cache.remove(&release.version);
        }
        self.verified
            .set(artifact)
            .map_err(|_| Error::Install("duplicate download".into()))
    }

    fn download(&self, release: Release, events: &DriverEvents) -> Result<DriverEvent> {
        events.emit(DriverEvent::Downloading {
            downloaded: 0,
            total: Some(release.asset.size),
        });
        let mut last = Instant::now();
        self.fetch(&release, |downloaded, total| {
            if last.elapsed() >= Duration::from_millis(100) {
                events.emit(DriverEvent::Downloading { downloaded, total });
                last = Instant::now();
            }
        })?;
        Ok(DriverEvent::Found(release))
    }

    fn install(
        &self,
        release: &Release,
        #[cfg(target_os = "linux")] language: &str,
    ) -> Result<DriverEvent> {
        let artifact = self
            .verified
            .get()
            .ok_or_else(|| Error::Install("no verified download".into()))?;
        let file: &std::path::Path = artifact.as_ref();
        // Consent consumes the persistent copy. Unlink it before Windows
        // locks the running installer image. The private stage remains
        // available to Retry if launching the installer fails.
        if let Some(cache) = self.cache() {
            cache.remove(&release.version);
        }
        // A deferred download may have sat on disk for hours. Recheck the
        // digest from the signed manifest immediately before use.
        verify::verify_sha256(
            file,
            release
                .sha256
                .as_deref()
                .ok_or_else(|| Error::VerificationRequired("missing sha256".into()))?,
        )?;
        #[cfg(target_os = "linux")]
        match self
            .channel
            .linux
            .ok_or(Error::UnsupportedPlatform("linux"))?
        {
            LinuxPackage::AppImage => {
                self.engine.install(artifact)?;
            }
            package => crate::updater::linux::install(package, file, language)?,
        }
        #[cfg(target_os = "windows")]
        crate::updater::windows::handoff(self._dir.path(), file, |installer| {
            std::process::Command::new(installer)
                .args(["/P", "/UPDATE", "/R"])
                .spawn()
                .map(|_| ())
        })?;
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        self.engine.install(artifact)?;
        Ok(DriverEvent::ReadyToRelaunch(release.version.clone()))
    }
}

/// One driver per attempt. Dropping a timed-out attempt disconnects its
/// event receiver, even if a blocking metadata request finishes later.
pub(super) struct Driver {
    #[cfg(target_os = "linux")]
    pub(super) language: String,
    app: AsyncApp,
    job: Arc<Job>,
    events: Option<DriverEvents>,
    release: Option<Release>,
    restart_path: std::path::PathBuf,
}

impl Driver {
    pub(super) fn new(channel: Channel, version: Version, cx: &App) -> Result<Self> {
        let restart_path = gpui_updater::current_install_root()?;
        #[cfg(target_os = "linux")]
        if channel.linux == Some(LinuxPackage::AppImage) && !LinuxPackage::mounted_appimage() {
            return Err(Error::Location("expected a mounted AppImage".into()));
        }
        if cfg!(target_os = "macos") && !restart_path.extension().is_some_and(|ext| ext == "app") {
            return Err(Error::Location("expected a macOS app bundle".into()));
        }
        #[cfg(windows)]
        let dir = crate::updater::windows::stage_in(&std::env::temp_dir())?;
        #[cfg(not(windows))]
        let dir = tempfile::tempdir()?;
        let engine = channel.engine(version, &dir);
        Ok(Self {
            #[cfg(target_os = "linux")]
            language: String::new(),
            app: cx.to_async(),
            job: Arc::new(Job {
                cache_dir: cache::directory(channel.format),
                channel,
                engine,
                cancel: CancelToken::new(),
                verified: OnceLock::new(),
                _dir: dir,
            }),
            events: None,
            release: None,
            restart_path,
        })
    }

    fn run(&self, work: impl FnOnce(&Job, &DriverEvents) -> Result<DriverEvent> + Send + 'static) {
        let job = self.job.clone();
        let events = self
            .events
            .clone()
            .expect("Updater starts its driver before use");
        self.app
            .background_executor()
            .spawn(async move {
                let event =
                    work(&job, &events).unwrap_or_else(|error| DriverEvent::Failed(error.into()));
                if !job.cancel.is_cancelled() {
                    events.emit(event);
                }
            })
            .detach();
    }

    pub(super) fn download(&mut self, release: Release) {
        self.release = Some(release.clone());
        self.run(move |job, events| job.download(release, events));
    }
}

impl UpdateDriver for Driver {
    fn start(&mut self, events: DriverEvents) {
        self.events = Some(events);
    }

    fn check(&mut self) {
        self.run(|job, events| {
            events.emit(DriverEvent::Checking);
            match job.engine.check()? {
                Some(release) => {
                    job.channel.validate(&release)?;
                    Ok(DriverEvent::Found(release))
                }
                None => {
                    if !job.cancel.is_cancelled()
                        && let Some(cache) = job.cache()
                    {
                        cache.prune(None);
                    }
                    Ok(DriverEvent::UpToDate)
                }
            }
        });
    }

    fn install(&mut self) {
        if let Some(release) = self.release.clone() {
            #[cfg(target_os = "linux")]
            let language = self.language.clone();
            self.run(move |job, events| {
                events.emit(DriverEvent::Installing);
                job.install(
                    &release,
                    #[cfg(target_os = "linux")]
                    &language,
                )
            });
        }
    }

    fn cancel(&mut self) {
        self.job.cancel.cancel();
        // A stalled body read can outlive GPUI shutdown. Unlink the partial
        // immediately as well as letting the engine observe cancellation.
        #[cfg(windows)]
        if self.job.verified.get().is_none() {
            crate::updater::windows::remove_partial(self.job._dir.path());
        }
    }

    fn relaunch(&mut self) {
        let path = self.restart_path.clone();
        self.app
            .spawn(async move |app| {
                let _ = app.update(|cx| {
                    if cfg!(target_os = "windows") {
                        // NSIS /R relaunches after it has replaced all resources.
                        cx.quit();
                    } else if cfg!(target_os = "linux") {
                        // GPUI 0.2.2 interpolates the path into shell source. Pass
                        // it as an argument instead, including spaces in AppImage paths.
                        if std::process::Command::new("/bin/sh")
                            .args([
                                "-c",
                                r#"while kill -0 "$1" 2>/dev/null; do sleep 0.1; done; exec "$2""#,
                                "amm-restart",
                            ])
                            .arg(std::process::id().to_string())
                            .arg(path)
                            .env_remove("APPIMAGE")
                            .env_remove("APPDIR")
                            .spawn()
                            .is_ok()
                        {
                            cx.quit();
                        }
                    } else {
                        cx.set_restart_path(path);
                        cx.restart();
                    }
                });
            })
            .detach();
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod reuse_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supports_only_shipped_bundles() {
        assert_eq!(format_for("macos", "aarch64", None), Some("dmg"));
        assert_eq!(format_for("macos", "x86_64", None), Some("dmg"));
        assert_eq!(format_for("windows", "x86_64", None), Some("nsis"));
        assert_eq!(
            format_for("linux", "x86_64", Some(LinuxPackage::Deb)),
            Some("deb")
        );
        assert_eq!(
            format_for("linux", "x86_64", Some(LinuxPackage::Rpm)),
            Some("rpm")
        );
        assert_eq!(
            format_for("linux", "x86_64", Some(LinuxPackage::AppImage)),
            Some("appimage")
        );
        assert!(asset_matches("appimage", "AMM.AppImage"));
        assert!(!asset_matches("deb", "AMM.AppImage"));
        assert!(!asset_matches("rpm", "AMM.deb"));
        assert!(asset_matches("nsis", "AMM-setup.exe"));
        assert!(!asset_matches("nsis", "bare.exe"));
        for bad in ["../bad-setup.exe", r"..\bad-setup.exe", "C:bad-setup.exe"] {
            assert!(!asset_matches("nsis", bad));
        }
        assert_eq!(format_for("linux", "x86_64", None), None);
        assert_eq!(
            format_for("linux", "aarch64", Some(LinuxPackage::Deb)),
            None
        );
    }

    #[test]
    fn test_channel_is_local_only() {
        assert!(is_loopback("http://127.0.0.1:1234/gpui.json"));
        assert!(!is_loopback("http://127.0.0.1:42@example.org/feed"));
        assert!(!is_loopback(MANIFEST_URL));
    }

    #[cfg(all(debug_assertions, not(feature = "test-updates")))]
    #[test]
    fn debug_never_contacts_production() {
        assert!(Channel::for_build(Some(LinuxPackage::Deb)).is_none());
    }
}
