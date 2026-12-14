"""Build the hidden GPUI example once, then render one preview per process on macOS."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
STAGE = ROOT / "target" / "gpui-capture"


def write_changed(path, text):
    if not path.exists() or path.read_text() != text:
        path.write_text(text)


def prepare_gpui(source):
    """GPUI 0.2.2 has no public offscreen target. Adapt only its private copy."""
    dest = STAGE / "gpui"
    if not dest.exists():
        with tempfile.TemporaryDirectory(dir=STAGE) as tmp:
            shutil.copytree(source, Path(tmp) / "gpui").rename(dest)

    def patch(file, edits):
        text = (source / "src" / file).read_text()
        for old, new, count in edits:
            if text.count(old) != count:
                raise SystemExit(f"GPUI capture patch no longer matches {file}: {old}")
            text = text.replace(old, new)
        write_changed(dest / "src" / file, text)

    # Window::present is private. A hidden window has no guaranteed display link.
    # dispatch_event returns a private type. Inject one local move after the
    # first layout, where GPUI already has hitboxes, without moving the OS cursor.
    present = """self.present();
        static HOVER: std::sync::Once = std::sync::Once::new();
        HOVER.call_once(|| {
            if let Ok(coords) = std::env::var("AMM_CAPTURE_HOVER") {
                let (x, y) = coords.split_once(',').expect("Expected AMM_CAPTURE_HOVER=x,y");
                let position = point(px(x.parse().unwrap()), px(y.parse().unwrap()));
                self.dispatch_event(PlatformInput::MouseMove(crate::MouseMoveEvent {
                    position, ..Default::default()
                }), cx);
            }
        });"""
    patch("window.rs", [("self.needs_present.set(true);", present, 1)])
    # Keep the normal scene encoder. Supply our own texture instead of a screen drawable.
    patch("platform/mac/metal_renderer.rs", [
        ("impl MetalRenderer {", 'include!("capture.rs");\nimpl MetalRenderer {', 1),
        ("let drawable = if let Some(drawable) = layer.next_drawable() {",
         "if self.capture_offscreen(scene, viewport_size) { return; }\n"
         "        let drawable = if let Some(drawable) = layer.next_drawable() {", 1),
        ("metal::MetalDrawableRef", "metal::TextureRef", 2),
        ("Some(drawable.texture())", "Some(drawable)", 1),
        ("&mut instance_buffer, drawable, viewport_size",
         "&mut instance_buffer, drawable.texture(), viewport_size", 1),
    ])
    write_changed(dest / "src/platform/mac/capture.rs",
                  (ROOT / "scripts/gpui-capture/metal.rs").read_text())


def build():
    host = subprocess.check_output(["rustc", "--print", "host-tuple"], text=True).strip()
    meta = json.loads(subprocess.check_output([
        "cargo", "metadata", "--format-version=1", "--offline", "--locked",
        "--filter-platform", host,
    ], cwd=ROOT))
    gpu = next((p for p in meta["packages"] if p["name"] == "gpui"), None)
    if not gpu or gpu["version"] != "0.2.2":
        raise SystemExit("Review the capture patch before changing GPUI 0.2.2")
    # Cargo must be free to resolve a path dependency without rewriting the app lockfile.
    STAGE.mkdir(parents=True, exist_ok=True)
    for directory in ("crates", "vendor"):
        source = ROOT / directory
        if not source.is_dir():
            continue
        link = STAGE / directory
        if not link.is_symlink():
            link.symlink_to(Path("../..") / directory, target_is_directory=True)
        if link.resolve() != source:
            raise SystemExit(f"Unexpected capture workspace link: {link}")
    prepare_gpui(Path(gpu["manifest_path"]).parent)
    # Keep the workspace's registry patches and override GPUI only for this build.
    write_changed(STAGE / "Cargo.toml", (ROOT / "Cargo.toml").read_text())
    shutil.copyfile(ROOT / "Cargo.lock", STAGE / "Cargo.lock")
    target = Path(meta["target_directory"])
    subprocess.run([
        "cargo", "build", "--offline", "--target-dir", target,
        "--config", "patch.crates-io.gpui.path=" + json.dumps(str(STAGE / "gpui")),
        "-p", "adofai-mod-manager", "--example", "capture",
    ], cwd=STAGE, check=True)
    return target / "debug/examples/capture"


def scenes(batch):
    if batch:
        lines = batch.read_text().splitlines()
    else:
        lines = [os.environ.get("AMM_PREVIEW", "")]
    result = {}
    for line in lines:
        name = line.strip()
        if not name or name.startswith("#"):
            continue
        if not re.fullmatch(r"(?:[\w-]+:)?[\w-]+", name):
            raise SystemExit(f"Invalid preview name: {name!r}")
        stem = name.split(":")[-1]
        if stem in result:
            raise SystemExit(f"Duplicate output name: {stem}.png")
        result[stem] = name
    if not result:
        raise SystemExit("Set AMM_PREVIEW or pass --batch with a nonempty list of scenes")
    return result


def capture(exe, scene, output, settings, size, delay):
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        path = Path(tmp)
        (path / "settings.json").write_text(json.dumps(settings))
        frame = path / "frame.png"
        env = dict(os.environ, AMM_CONFIG_DIR=str(path), AMM_PREVIEW=scene, AMM_SIZE=size,
                   AMM_CAPTURE_PNG=str(frame), AMM_CAPTURE_DELAY_MS=str(delay))
        try:
            subprocess.run([exe], env=env, check=True, timeout=15 + delay / 1000)
        except subprocess.TimeoutExpired:
            raise SystemExit(f"Timed out capturing {scene}") from None
        except subprocess.CalledProcessError as error:
            raise SystemExit(f"Capture failed for {scene} (exit {error.returncode})") from None
        data = frame.read_bytes()
        if (not data.startswith(b"\x89PNG\r\n\x1a\n") or data[-8:-4] != b"IEND"
                or "%dx%d" % struct.unpack(">II", data[16:24]) != size):
            raise SystemExit(f"Invalid {size} capture for {scene}")
        frame.replace(output)
        print(f"{scene}  {size}  {output}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="PNG path, or destination folder in batch mode")
    parser.add_argument("--batch", type=Path, help="Text file with one AMM_PREVIEW per line")
    parser.add_argument("--lang", choices=["ko", "en", "zh", "es", "system"])
    parser.add_argument("--delay-ms", type=int, default=300, help="Wait for preview assets")
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("This example requires macOS and Metal")
    size = os.getenv("AMM_SIZE", "1120x780")
    if size not in ("1120x780", "900x560"):
        parser.error("AMM_SIZE must be 1120x780 or 900x560")
    if not 0 <= args.delay_ms <= 60000:
        parser.error("--delay-ms must be between 0 and 60000")
    if not args.batch and args.output.suffix.lower() != ".png":
        parser.error("Provide the destination .png file")
    jobs = scenes(args.batch)
    settings = {"language": "system", "welcomeSeen": True, "completed": True}
    if profile := os.getenv("AMM_CONFIG_DIR"):
        file = Path(profile) / "settings.json"
        if file.exists():
            settings = json.loads(file.read_text())
            if not isinstance(settings, dict):
                parser.error(f"Expected an object in {file}")
    if args.lang:
        settings["language"] = args.lang
    settings["autoUpdate"] = False
    exe = build()
    for stem, scene in jobs.items():
        out = args.output / (stem + ".png") if args.batch else args.output
        capture(exe, scene, out.absolute(), settings, size, args.delay_ms)


if __name__ == "__main__":
    main()
