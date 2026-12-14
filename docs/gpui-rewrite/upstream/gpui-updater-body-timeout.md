# Progressing downloads restart every 30 seconds with ureq 3.6

## Environment

- gpui-updater-core 0.4.4 with ureq 3.6.0, macOS arm64
- Static manifest, loopback HTTP, no ETag and no Range support
- App-level download deadline of five minutes

## Reproduction

1. Serve a 29,800,203-byte artifact at 768 KiB/s. Send a normal 200 response with Content-Length and keep the connection active throughout.
2. Use `UpdateEngine::download` with the default HTTP options. Record request count and bytes received.
3. Compare with an ordinary HTTP GET to the same server.

The control transfer finished in 38.635 seconds with the expected SHA-256. The updater cut a progressing response after about 30 seconds and restarted at byte zero. All six attempts failed. With ETag and byte ranges the interruptions still occur, but a 206 response can mask them.

A smaller regression case uses a single TCP listener on loopback. Send HTTP 200 and Content-Length 33, send one byte immediately and one byte each second for 32 seconds, and refuse additional connections. In a local test the original client closed early and the server hit BrokenPipe. The patched client received all 33 bytes from one connection.

## Expected behavior

Each transport read should tolerate up to 30 seconds of inactivity. A download that continues making progress should run until completion or cancellation by the app.

## Suggested change

In `src/http.rs`, `download_agent` currently sets `timeout_recv_body(Some(stall))`. In ureq 3.6 that budget spans the entire body, including time between reads. Use `timeout_per_read(Some(stall))` and require a compatible ureq version. The per-read setting also covers transport reads during setup and headers. Keep the existing DNS, connection and pre-body deadlines.

For a second test, send one byte and hold the connection open. Confirm that a new request arrives after the stall timeout and that its complete response replaces the partial file. We confirmed both cases with the change above. No changes to signature verification or resume validation are needed.
