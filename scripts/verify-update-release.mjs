import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { targets, validateSignedVersion } from "./prepare-update-release.mjs";

function uploadedAsset(release, name) {
  const asset = release.assets.find((item) => item.name === name);
  if (asset?.state !== "uploaded" || !(asset.size > 0))
    throw new Error(`Missing uploaded asset: ${name}`);
  return asset;
}

function verifyUrl(release, update, platform) {
  const url = new URL(update.url);
  const asset = uploadedAsset(release, url.pathname.split("/").at(-1));
  // Draft asset URLs use an untagged-* placeholder until publication.
  const uploaded = new URL(asset.url);
  const parts = uploaded.pathname.split("/");
  if (release.isDraft && parts.at(-2)?.startsWith("untagged-")) {
    parts[parts.length - 2] = release.tagName;
    uploaded.pathname = parts.join("/");
  }
  if (uploaded.href !== url.href) throw new Error(`Incorrect release URL: ${platform}`);
  return asset;
}

export function verifyManifest(manifest, release) {
  if (release.tagName !== `v${manifest.version}`) throw new Error("Release version mismatch");
  const platforms = Object.keys(manifest.platforms);
  if (
    platforms.length !== Object.keys(targets).length ||
    platforms.some((platform) => !Object.hasOwn(targets, platform))
  )
    throw new Error("Missing or unexpected Tauri platform");
  for (const [platform, update] of Object.entries(manifest.platforms)) {
    const suffix = platform === "windows-x86_64" ? "-setup.exe" : targets[platform].suffix;
    if (!new URL(update.url).pathname.endsWith(suffix))
      throw new Error(`Incorrect format: ${platform}`);
    validateSignedVersion(update.signature, manifest.version, platform);
    verifyUrl(release, update, platform);
  }
  return Object.keys(manifest.platforms).length;
}

export function verifyGpuiManifest(manifest, release) {
  if (manifest.schema_version !== 1 || release.tagName !== `v${manifest.version}`)
    throw new Error("GPUI release version mismatch");
  for (const name of ["latest.json", "gpui.json", "gpui.json.minisig", "latest.json.minisig"])
    uploadedAsset(release, name);
  const expected = new Set([
    "macos-aarch64-dmg",
    "macos-x86_64-dmg",
    "windows-x86_64-nsis",
    "linux-x86_64-deb",
    "linux-x86_64-rpm",
    "linux-x86_64-appimage",
  ]);
  for (const update of manifest.assets) {
    const id = `${update.os}-${update.arch}-${update.format}`;
    const suffix = {
      dmg: ".dmg",
      nsis: "-setup.exe",
      deb: ".deb",
      rpm: ".rpm",
      appimage: ".AppImage",
    }[update.format];
    if (!suffix || !update.name.endsWith(suffix)) throw new Error(`Incorrect format: ${id}`);
    if (!expected.delete(id)) throw new Error(`Unexpected GPUI asset: ${id}`);
    validateSignedVersion(Buffer.from(update.signature).toString("base64"), manifest.version, id);
    const asset = verifyUrl(release, update, id);
    if (
      asset.name !== update.name ||
      asset.size !== update.size ||
      !/^[a-f0-9]{64}$/.test(update.sha256) ||
      (asset.digest && asset.digest !== `sha256:${update.sha256}`)
    )
      throw new Error(`GPUI asset metadata mismatch: ${id}`);
  }
  if (expected.size) throw new Error(`Missing GPUI assets: ${[...expected].join(", ")}`);
  return manifest.assets.length;
}

export function verifyDraft(latest, gpui, release) {
  if (release.isDraft !== true) throw new Error("Only draft verification is permitted");
  const legacyCount = verifyManifest(latest, release);
  const gpuiCount = verifyGpuiManifest(gpui, release);
  if (latest.notes !== gpui.notes || latest.pub_date !== gpui.published_at)
    throw new Error("Release notes or publication times differ");
  for (const asset of gpui.assets) {
    if (asset.os === "macos") continue;
    const platform = asset.os === "windows" ? "windows-x86_64" : `linux-x86_64-${asset.format}`;
    const update = latest.platforms[platform];
    if (
      update.url !== asset.url ||
      Buffer.from(update.signature, "base64").toString() !== asset.signature
    )
      throw new Error(`Inconsistent Tauri and GPUI files for ${platform}`);
  }
  return { legacyCount, gpuiCount };
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const [manifestPath, releasePath, gpuiPath] = process.argv.slice(2);
  const json = (path) => JSON.parse(readFileSync(path, "utf8"));
  const { legacyCount, gpuiCount } = verifyDraft(
    json(manifestPath),
    json(gpuiPath),
    json(releasePath),
  );
  console.log(`Verified ${legacyCount} Tauri and ${gpuiCount} GPUI update URLs.`);
}
