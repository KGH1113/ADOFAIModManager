import { execFileSync } from "node:child_process";
import {
  chmodSync,
  cpSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { checkMachO, copyPayload, minimumMacOS, publishEngine } from "./desktop-engine.mjs";
import { normalizePackageModes } from "./package-modes.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const { values } = parseArgs({
  options: {
    binary: { type: "string" },
    version: { type: "string" },
    out: { type: "string" },
    arch: { type: "string", default: process.arch },
    engine: { type: "string" },
  },
});
const { arch } = values;
const release = join(process.env.CARGO_TARGET_DIR || join(root, "target"), "release");
const binary = values.binary ?? join(release, "adofai-mod-manager");
const version = values.version ?? JSON.parse(
  execFileSync("cargo", ["metadata", "--locked", "--no-deps", "--format-version", "1"], {
    cwd: root, encoding: "utf8",
  }),
).packages.find((pkg) => pkg.name === "adofai-mod-manager")?.version;
if (process.platform !== "darwin" || !["arm64", "x64"].includes(arch))
  throw new Error("Requires macOS and --arch arm64 or x64");
if (!binary || !/^\d+\.\d+\.\d+$/.test(version ?? ""))
  throw new Error(
    "Usage: package-macos.mjs [--binary PATH] [--version X.Y.Z] [--out DIR] [--engine PATH]",
  );

const product = "ADOFAI Mod Manager";
const executable = "adofai-mod-manager";
const rid = `osx-${arch}`;
const minimum = minimumMacOS(rid);
const output = resolve(values.out ?? join(root, "build", `macos-${arch}`, version));
const suffix = arch === "arm64" ? "aarch64" : "x64";
const base = `ADOFAI.Mod.Manager_${version}_${suffix}`;

function run(command, ...args) {
  execFileSync(command, args, {
    cwd: root,
    stdio: "inherit",
    env: { ...process.env, COPYFILE_DISABLE: "1" },
  });
}

function icon(resources, stage) {
  const set = join(stage, "AppIcon.iconset");
  mkdirSync(set);
  for (const size of [16, 32, 128, 256, 512]) {
    for (const scale of [1, 2]) {
      const pixels = String(size * scale);
      const file = `icon_${size}x${size}${scale === 2 ? "@2x" : ""}.png`;
      execFileSync("sips", [
        "-z",
        pixels,
        pixels,
        join(root, "Resources/AppIconMaster.png"),
        "--out",
        join(set, file),
      ]);
    }
  }
  run("iconutil", "-c", "icns", set, "-o", join(resources, "AppIcon.icns"));
}

function bundle(stage) {
  const image = join(stage, "image");
  const appName = `${product}.app`;
  const app = join(image, appName);
  const contents = join(app, "Contents");
  const macos = join(contents, "MacOS");
  const resources = join(contents, "Resources");
  mkdirSync(macos, { recursive: true });
  mkdirSync(resources);
  for (const [source, name] of [
    [resolve(binary), executable],
    [engine, "UMMInstallerEngine"],
  ]) {
    const path = join(macos, name);
    cpSync(source, path);
    chmodSync(path, 0o755);
    run("codesign", "--force", "--sign", "-", path);
  }
  copyPayload(resources, rid);
  cpSync(join(root, "Resources/ThirdPartyNotices"), join(resources, "ThirdPartyNotices"), {
    recursive: true,
  });
  icon(resources, stage);
  const plist = join(contents, "Info.plist");
  writeFileSync(
    plist,
    JSON.stringify({
      CFBundleIdentifier: "com.kgh.ADOFAIModManager",
      CFBundleName: product,
      CFBundleDisplayName: product,
      CFBundleExecutable: executable,
      CFBundleVersion: version,
      CFBundleShortVersionString: version,
      CFBundleInfoDictionaryVersion: "6.0",
      CFBundlePackageType: "APPL",
      CFBundleIconFile: "AppIcon.icns",
      LSMinimumSystemVersion: minimum,
      NSHighResolutionCapable: true,
      CFBundleDocumentTypes: [
        {
          CFBundleTypeName: "UMM Mod Archive",
          CFBundleTypeRole: "Viewer",
          CFBundleTypeExtensions: ["zip"],
          LSItemContentTypes: ["public.zip-archive"],
          LSHandlerRank: "Alternate",
        },
      ],
    }),
  );
  run("plutil", "-convert", "xml1", plist);
  run("plutil", "-lint", plist);
  run("codesign", "--force", "--sign", "-", app);
  normalizePackageModes(image, [join(macos, executable), join(macos, "UMMInstallerEngine")]);
  run("codesign", "--verify", "--deep", "--strict", "--verbose=2", app);

  const dmg = join(output, `${base}.dmg`);
  const archive = join(output, `${base}.app.tar.gz`);
  run("hdiutil", "create", "-volname", product, "-srcfolder", image, "-format", "UDZO", dmg);
  // The Tauri installer strips exactly one path component.
  run("tar", "--no-xattrs", "-czf", archive, "-C", image, appName);
  renameSync(app, join(output, appName));
  run("plutil", "-p", join(output, appName, "Contents/Info.plist"));
  for (const file of [dmg, archive]) {
    chmodSync(file, 0o644);
    console.log(`${file} (${statSync(file).size} bytes)`);
  }
}

mkdirSync(output, { recursive: true });
if (readdirSync(output).length > 0)
  throw new Error(`Expected an empty output directory: ${output}`);
checkMachO(resolve(binary), rid);
const engine = values.engine
  ? resolve(values.engine)
  : values.binary ? publishEngine(rid) : join(release, "UMMInstallerEngine");
checkMachO(engine, rid);
const stage = mkdtempSync(join(output, ".stage-"));
try {
  bundle(stage);
} finally {
  rmSync(stage, { recursive: true, force: true });
}
