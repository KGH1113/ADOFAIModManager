import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { basename, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

// Updater platform -> the release build that produces it (downloaded into
// `update-<build>/`) and its update file. Add the architecture suffix to
// older macOS bundle names that do not already include it.
// Linux installs look up `linux-x86_64-<bundle>` first, then `linux-x86_64`.
const targets = {
  "darwin-aarch64": { build: "aarch64-apple-darwin", suffix: ".app.tar.gz", arch: "aarch64" },
  "darwin-x86_64": { build: "x86_64-apple-darwin", suffix: ".app.tar.gz", arch: "x64" },
  "windows-x86_64": { build: "x86_64-pc-windows-msvc", suffix: ".exe" },
  "linux-x86_64-deb": { build: "x86_64-unknown-linux-gnu", suffix: ".deb" },
  "linux-x86_64-rpm": { build: "x86_64-unknown-linux-gnu", suffix: ".rpm" },
};
// The AppImage updater writes whatever it downloads over the running AppImage
// and cannot move an install to deb or rpm. The AppImage therefore ships one
// last time, with the release that asks its users to reinstall, under the plain
// key AppImage installs fall back to. Later manifests omit that key, because
// pointing it at a package would overwrite the AppImage with that package.
// Never repurpose that fallback key for a native package.
export const LAST_APPIMAGE_VERSION = "0.2.6";
const appImageTarget = {
  "linux-x86_64": { build: "x86_64-unknown-linux-gnu", suffix: ".AppImage" },
};

function compareVersions(left, right) {
  const [a, b] = [left, right].map((version) => version.split(".").map(Number));
  return a.map((part, index) => part - b[index]).find((difference) => difference !== 0) ?? 0;
}

export function shipsAppImage(version) {
  return compareVersions(version, LAST_APPIMAGE_VERSION) <= 0;
}

export function linuxBundles(version) {
  return shipsAppImage(version) ? "appimage,deb,rpm" : "deb,rpm";
}

// GitHub normalizes spaces and special characters in uploaded asset names.
// Normalize before copying and constructing URLs so the manifest matches exactly.
export function releaseAssetName(path) {
  return basename(path).replace(/[^A-Za-z0-9._-]/g, ".");
}

export function selectArtifacts(files, version) {
  const wanted = shipsAppImage(version) ? { ...targets, ...appImageTarget } : targets;
  return selectSigned(files, wanted);
}

// The GPUI channel takes a signed DMG for each Mac. NSIS and the two
// Linux packages are shared byte-for-byte with the Tauri bridge.
const gpuiTargets = {
  ...targets,
  "darwin-aarch64": { ...targets["darwin-aarch64"], suffix: ".dmg" },
  "darwin-x86_64": { ...targets["darwin-x86_64"], suffix: ".dmg" },
};

function selectSigned(files, wanted) {
  return Object.entries(wanted).map(([platform, { build, suffix, arch }]) => {
    const matches = files.filter(
      (file) =>
        file.endsWith(suffix) &&
        files.includes(`${file}.sig`) &&
        file.split(/[\\/]/).includes(`update-${build}`),
    );
    if (matches.length !== 1) throw new Error(`Expected one signed artifact for ${platform}`);
    const name = releaseAssetName(matches[0]);
    if (
      platform === "windows-x86_64" &&
      !name.endsWith("-setup.exe") &&
      !matches[0].split(/[\\/]/).includes("nsis")
    )
      throw new Error("Expected an NSIS installer, refusing a bare Windows executable");
    if (
      arch &&
      ["aarch64", "x64"].some((other) => other !== arch && name.endsWith(`_${other}${suffix}`))
    )
      throw new Error(`Mismatched macOS architecture for ${platform}`);
    const asset =
      arch && !name.endsWith(`_${arch}${suffix}`)
        ? `${name.slice(0, -suffix.length)}_${arch}${suffix}`
        : name;
    return { platform, source: matches[0], asset };
  });
}

// This checks version metadata; the updater also verifies the cryptographic signature.
export function validateSignedVersion(signature, version, platform) {
  const comment = Buffer.from(signature, "base64").toString("utf8").split(/\r?\n/)[2];
  const signedVersion = comment?.startsWith("trusted comment: ")
    ? comment
        .slice("trusted comment: ".length)
        .split("\t")
        .find((field) => field.startsWith("version:"))
        ?.slice("version:".length)
    : undefined;
  if (signedVersion !== version) {
    throw new Error(`Missing or mismatched signed version for ${platform}`);
  }
}

function validateRelease(version, tag, repository) {
  if (!/^\d+\.\d+\.\d+$/.test(version) || tag !== `v${version}`) {
    throw new Error("Release tag must match the stable application version (vX.Y.Z).");
  }
  if (!/^[\w.-]+\/[\w.-]+$/.test(repository)) throw new Error("Invalid repository");
}

export function createManifest(version, tag, repository, files, readSignature) {
  validateRelease(version, tag, repository);
  const platforms = {};
  for (const { platform, source, asset } of selectArtifacts(files, version)) {
    const signature = readSignature(`${source}.sig`).trim();
    if (!signature) throw new Error(`Empty signature for ${platform}`);
    validateSignedVersion(signature, version, platform);
    platforms[platform] = {
      signature,
      url: `https://github.com/${repository}/releases/download/${tag}/${asset}`,
    };
  }
  return { version, platforms };
}

export function createGpuiManifest(
  version,
  tag,
  repository,
  files,
  readSignature,
  readBytes = readFileSync,
) {
  validateRelease(version, tag, repository);
  const assets = selectSigned(files, gpuiTargets).map(({ platform, source, asset }) => {
    const signature = readSignature(`${source}.sig`).trim();
    validateSignedVersion(signature, version, platform);
    const [target, arch, pkg] = platform.split("-");
    const os = target === "darwin" ? "macos" : target;
    const format = pkg ?? (os === "macos" ? "dmg" : "nsis");
    const bytes = readBytes(source);
    if (!bytes.length) throw new Error(`Empty update file for ${platform}`);
    return {
      name: asset,
      url: `https://github.com/${repository}/releases/download/${tag}/${asset}`,
      os,
      arch,
      format,
      size: bytes.length,
      sha256: createHash("sha256").update(bytes).digest("hex"),
      // The Tauri CLI wraps the entire four-line minisign text in base64.
      signature: Buffer.from(signature, "base64").toString("utf8"),
    };
  });
  if (new Set(assets.map((asset) => asset.name)).size !== assets.length)
    throw new Error("Duplicate GPUI asset name");
  return { schema_version: 1, version, assets };
}

function walk(directory) {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name);
    return entry.isDirectory() ? walk(path) : [path];
  });
}

export function validateVersions(root, tag) {
  // The app inherits the workspace version. During the migration the
  // standalone updater crate can also run these tests before integration.
  const workspace = existsSync(join(root, "Cargo.toml"));
  const manifest = workspace ? "Cargo.toml" : "crates/amm-update/Cargo.toml";
  const { packages } = JSON.parse(
    execFileSync(
      "cargo",
      ["metadata", "--format-version", "1", "--no-deps", "--manifest-path", manifest],
      { cwd: root, encoding: "utf8" },
    ),
  );
  const pkg = workspace ? "adofai-mod-manager" : "amm-update";
  const version = packages.find((entry) => entry.name === pkg)?.version;
  if (!version || !/^\d+\.\d+\.\d+$/.test(version) || tag !== `v${version}`)
    throw new Error("Release tag must match the stable Cargo application version.");
  return version;
}

export function assembleRelease(version, tag, repository, input, output, notes) {
  const files = walk(input);
  const readSignature = (path) => readFileSync(path, "utf8");
  const legacy = createManifest(version, tag, repository, files, readSignature);
  const gpui = createGpuiManifest(version, tag, repository, files, readSignature);
  const date = new Date().toISOString();
  mkdirSync(output, { recursive: true });
  if (readdirSync(output).length) throw new Error("Expected empty release output directory");
  const selected = [...selectArtifacts(files, version), ...selectSigned(files, gpuiTargets)];
  const outputs = new Map();
  for (const { source, asset } of selected) {
    if (outputs.has(asset) && outputs.get(asset) !== source)
      throw new Error(`Duplicate release asset: ${asset}`);
    if (statSync(source).size === 0) throw new Error(`Empty update file: ${asset}`);
    outputs.set(asset, source);
  }
  for (const [name, source] of outputs) cpSync(source, join(output, name));
  for (const [name, data] of [
    ["latest.json", { ...legacy, notes, pub_date: date }],
    ["gpui.json", { ...gpui, notes, published_at: date }],
  ]) {
    writeFileSync(join(output, name), `${JSON.stringify(data, null, 2)}\n`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const linuxOnly = process.argv[2] === "--linux-bundles";
  const [tag, input, output, notesFile] = process.argv.slice(linuxOnly ? 3 : 2);
  const version = validateVersions(process.cwd(), tag);
  if (linuxOnly) console.log(linuxBundles(version));
  else if (input && output) {
    const notes = notesFile ? readFileSync(notesFile, "utf8") : "";
    assembleRelease(version, tag, process.env.GITHUB_REPOSITORY, input, output, notes);
  }
}
