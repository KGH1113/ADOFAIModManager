//! Exercise the real 30 s upstream transport threshold over loopback. This
//! fixture serves one response without ETag or range support, so a retry
//! cannot disguise a transfer that was interrupted despite making progress.
use gpui_updater::{
    Asset, EngineConfig, HttpOptions, Release, StaticManifestSource, UpdateEngine, Verification,
    Version,
};
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::Duration,
};

fn request(listener: &TcpListener) -> TcpStream {
    let (mut stream, _) = listener.accept().unwrap();
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
        assert!(!line.to_ascii_lowercase().starts_with("range:"));
        line.clear();
    }
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Length: 33\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    stream
}

fn download(server: impl FnOnce(TcpListener) + Send + 'static) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/app.bin", listener.local_addr().unwrap());
    let server = thread::spawn(move || server(listener));
    let dir = tempfile::tempdir().unwrap();
    let engine = UpdateEngine::new(
        StaticManifestSource::new(&url),
        EngineConfig::new(Version::new(1, 0, 0))
            .http(HttpOptions::new().no_proxy())
            .install_root(dir.path().join("app"))
            .download_dir(dir.path().join("download"))
            // The test artifact is a tiny byte sequence, not an installable bundle.
            .verification(Verification::Off),
    );
    let release = Release::new(Version::new(1, 0, 1), Asset::new("app.bin", url, 33));
    let file = engine.download(&release, |_, _| {}).unwrap();
    assert_eq!(std::fs::read(file.path()).unwrap(), [42; 33]);
    server.join().unwrap();
}

#[test]
fn progressing_body_can_last_longer_than_thirty_seconds() {
    download(|listener| {
        let mut stream = request(&listener);
        drop(listener);
        stream.write_all(&[42]).unwrap();
        for _ in 0..32 {
            thread::sleep(Duration::from_secs(1));
            stream.write_all(&[42]).unwrap();
        }
    });
}

#[test]
fn stalled_body_still_times_out_and_retries() {
    download(|listener| {
        let mut stalled = request(&listener);
        let start = std::time::Instant::now();
        stalled.write_all(&[1]).unwrap();
        // Hold this connection open. If the stall timeout vanishes, close it
        // after a bounded wait and fail instead of hanging CI indefinitely.
        stalled
            .set_read_timeout(Some(Duration::from_secs(45)))
            .unwrap();
        let mut buf = [0];
        match std::io::Read::read(&mut stalled, &mut buf) {
            Ok(0) => {}
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => {}
            result => panic!("expected idle connection to close, got {result:?}"),
        }
        assert!(start.elapsed() >= Duration::from_secs(29));
        request(&listener).write_all(&[42; 33]).unwrap();
    });
}
