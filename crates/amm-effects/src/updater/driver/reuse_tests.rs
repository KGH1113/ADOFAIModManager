use super::*;
use gpui_updater::{Asset, BundleVersion};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::thread;

// Tauri signer 2.11.5, disposable key, --app-version 0.4.1.
const BODY: &[u8] = b"signed update body\n";
const KEY: &str = "RWS98/HKYRlMGfHcGJUpIUUfqyeUWMrpIiYHRWW0LAEoQ21HbMaq3xsd";
const SHA: &str = "d9ad6a478182e787ef7b1f455e98b3d2a9d81428ccea4f6469b88b4646f0bbdf";
const SIGNATURE: &str = "untrusted comment: signature from tauri secret key
RUS98/HKYRlMGcRhjyQQ0oSWjAn6f0D+sV+PfFO8OJ/0kM8ZN8+ImHB6ooj4oVhLlckiUcUjXTnQ/hFR0HvAODfas6oVVye3Xg8=
trusted comment: timestamp:1797260392\tfile:payload\tversion:0.4.1
NjKhiutNTG+InqYzL9h5SiPB5hyWQqXGOpqmQtAn/JjNFKtF6ZKFTJHdp/MIieYm0I0fL1ez0VVBqjcNghJRBA==";

fn job(cache: &Path) -> Job {
    let dir = tempfile::tempdir().unwrap();
    let channel = Channel {
        url: "http://127.0.0.1/fixture".into(),
        key: KEY.into(),
        format: "nsis",
        linux: None,
    };
    let config = channel
        .config(Version::new(0, 3, 2), &dir, HttpOptions::new().no_proxy())
        .install_root(dir.path().join("package"))
        // The signed bytes are a test vector, not a macOS disk image.
        .bundle_version(BundleVersion::Ignore);
    Job {
        engine: UpdateEngine::new(StaticManifestSource::new(&channel.url), config),
        channel,
        cache_dir: Some(cache.to_owned()),
        cancel: CancelToken::new(),
        verified: OnceLock::new(),
        _dir: dir,
    }
}

// A single successful GET. Every subsequent request gets a terminal 404,
// so a cache miss cannot masquerade as successful reuse.
fn fixture(expected_gets: usize, run: impl FnOnce(&Path, Release)) {
    let cache = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let mut gets = 0;
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(&stream);
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 {
                break;
            }
            assert!(line.starts_with("GET "));
            while line != "\r\n" {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
            }
            gets += 1;
            let (status, body) = if gets == 1 {
                ("200 OK", BODY)
            } else {
                ("404 Not Found", &[][..])
            };
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(body).unwrap();
        }
        gets
    });
    let release = Release::new(
        Version::new(0, 4, 1),
        Asset::new(
            "ADOFAI.Mod.Manager_0.4.1_x64-setup.exe",
            format!("http://{addr}/setup"),
            BODY.len() as u64,
        ),
    )
    .with_sha256(SHA)
    .with_minisign_signature(SIGNATURE);
    let first = job(cache.path());
    first.channel.validate(&release).unwrap();
    first.fetch(&release, |_, _| {}).unwrap();
    let stage = first._dir.path().to_owned();
    drop(first);
    assert!(!stage.exists());
    run(cache.path(), release);
    drop(TcpStream::connect(addr).unwrap());
    assert_eq!(server.join().unwrap(), expected_gets);
}

#[test]
fn deferred_installer_survives_two_restarts_with_one_get() {
    fixture(1, |cache, release| {
        for _ in 0..2 {
            let next = job(cache);
            next.fetch(&release, |_, _| {}).unwrap();
            let file: &Path = next.verified.get().unwrap().as_ref();
            assert_eq!(fs::read(file).unwrap(), BODY);
        }
    });
}

#[test]
fn invalid_candidates_are_rejected_and_evicted_even_when_refresh_fails() {
    for case in ["size", "contents", "hash", "signature", "binding", "newer"] {
        fixture(2, |cache, mut release| {
            let cached = cache.join("verified-0.4.1");
            match case {
                "size" => release.asset.size += 1,
                "contents" => fs::write(&cached, vec![0; BODY.len()]).unwrap(),
                "hash" => release.sha256 = Some("0".repeat(64)),
                "signature" => release.signature = Some(SIGNATURE.replace("RUS98", "RUS99")),
                "binding" => {
                    release.version.patch += 1;
                    // Simulate a relabelled candidate with the right hash
                    // and a valid signature for the previous version.
                    fs::rename(&cached, cache.join("verified-0.4.2")).unwrap();
                }
                "newer" => release.version.patch += 1,
                _ => unreachable!(),
            }
            let next = job(cache);
            assert!(next.fetch(&release, |_, _| {}).is_err(), "{case}");
            assert!(next.verified.get().is_none(), "{case}");
            assert!(!cached.exists(), "{case}");
            assert!(!cache.join("verified-0.4.2").exists(), "{case}");
        });
    }
}

#[test]
fn cancelled_attempt_does_not_evict_a_deferred_installer() {
    fixture(1, |cache, release| {
        let cancelled = job(cache);
        cancelled.cancel.cancel();
        assert!(cancelled.fetch(&release, |_, _| {}).is_err());
        drop(cancelled);
        job(cache).fetch(&release, |_, _| {}).unwrap();
    });
}

#[test]
fn tampering_after_reuse_is_rejected_on_consent() {
    fixture(1, |cache, release| {
        let next = job(cache);
        next.fetch(&release, |_, _| {}).unwrap();
        let file: &Path = next.verified.get().unwrap().as_ref();
        fs::write(file, b"changed after verification").unwrap();
        let Err(error) = next.install(
            &release,
            #[cfg(target_os = "linux")]
            "ko",
        ) else {
            panic!("tampered installer was accepted");
        };
        assert_eq!(error.kind(), gpui_updater::ErrorKind::Verification);
        assert!(!cache.join("verified-0.4.1").exists());
    });
}
