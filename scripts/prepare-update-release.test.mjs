import { describe, expect, it } from "bun:test";
import { chmodSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import {
  assembleRelease,
  createGpuiManifest,
  createManifest,
  selectArtifacts,
  validateVersions,
} from "./prepare-update-release.mjs";
import { verifyDraft, verifyGpuiManifest, verifyManifest } from "./verify-update-release.mjs";
import { checkPackageListing, normalizePackageModes } from "./package-modes.mjs";

describe("package permissions", () => {
  it.skipIf(process.platform === "win32")("normalizes private sources in the staging tree", () => {
    const root = mkdtempSync(join(tmpdir(), "amm-modes-"));
    try {
      const resources = join(root, "ADOFAI Mod Manager");
      const program = join(root, "AppRun");
      const payload = join(resources, "0Harmony.dll");
      mkdirSync(resources, { mode: 0o700 });
      writeFileSync(program, "app", { mode: 0o600 });
      writeFileSync(payload, "test", { mode: 0o600 });
      const mode = (file) => statSync(file).mode & 0o777;
      normalizePackageModes(root, [program]);
      expect([root, resources, program, payload].map(mode)).toEqual([0o755, 0o755, 0o755, 0o644]);
      chmodSync(payload, 0o755);
      normalizePackageModes(root, [program]);
      expect(mode(payload)).toBe(0o644);
      expect(() => normalizePackageModes(root, [join(root, "missing")])).toThrow("Missing");
    } finally {
      rmSync(root, { recursive: true });
    }
  });

  it("rejects private files or inaccessible directories in finished archives", () => {
    const files = "-rwxr-xr-x root/root 1 2026-01-01 ./AppRun\n-rw-r--r-- /usr/lib/test";
    expect(checkPackageListing(files)).toBe(2);
    expect(() => checkPackageListing(files + "\n-rw------- root/root 1 license")).toThrow("license");
    expect(() => checkPackageListing(files + "\ndrwx------ /usr/share")).toThrow("/usr/share");
    expect(() => checkPackageListing("unexpected output")).toThrow("No regular files");
  });
});

const files = [
  "update-aarch64-apple-darwin/macos/ADOFAI Mod Manager.app.tar.gz",
  "update-x86_64-apple-darwin/macos/ADOFAI Mod Manager.app.tar.gz",
  "update-x86_64-pc-windows-msvc/nsis/manager-setup.exe",
  "update-x86_64-unknown-linux-gnu/appimage/manager.AppImage",
  "update-x86_64-unknown-linux-gnu/deb/manager_amd64.deb",
  "update-x86_64-unknown-linux-gnu/rpm/manager.x86_64.rpm",
].flatMap((path) => [path, `${path}.sig`]);
const signatureWithComment = (comment) =>
  Buffer.from(
    `untrusted comment: test fixture\nsignature\ntrusted comment: ${comment}\nglobal-signature\n`,
  ).toString("base64");
const signature = signatureWithComment("timestamp:1\tfile:manager\tversion:0.3.0");
const assetsOf = (manifest) =>
  Object.fromEntries(
    Object.entries(manifest.platforms).map(([platform, { url }]) => [
      platform,
      url.split("/").at(-1),
    ]),
  );
describe("update release manifest", () => {
  it("validates draft placeholder URLs and published URLs without accepting renamed assets", () => {
    const manifest = createManifest("0.3.0", "v0.3.0", "owner/repo", files, () => signature);
    for (const isDraft of [true, false]) {
      const assets = Object.values(manifest.platforms).map(({ url }) => ({
        name: new URL(url).pathname.split("/").at(-1),
        state: "uploaded",
        size: 100,
        url: isDraft ? url.replace("/v0.3.0/", "/untagged-test/") : url,
      }));
      const release = { tagName: "v0.3.0", isDraft, assets };
      expect(verifyManifest(manifest, release)).toBe(6);
      expect(() => verifyManifest(manifest, { ...release, assets: assets.slice(1) })).toThrow();
      expect(() => verifyManifest(manifest, { ...release, tagName: "v0.4.0" })).toThrow();
    }
  });
  it("assembles all supported targets using GitHub-safe names and signature content", () => {
    const manifest = createManifest(
      "0.3.0",
      "v0.3.0",
      "KGH1113/ADOFAIModManager",
      files,
      () => `${signature}\n`,
    );
    expect(Object.keys(manifest.platforms)).toHaveLength(6);
    expect(manifest.platforms["darwin-aarch64"]).toEqual({
      signature,
      url: "https://github.com/KGH1113/ADOFAIModManager/releases/download/v0.3.0/ADOFAI.Mod.Manager_aarch64.app.tar.gz",
    });
    expect(manifest.platforms["darwin-x86_64"]).toEqual({
      signature,
      url: "https://github.com/KGH1113/ADOFAIModManager/releases/download/v0.3.0/ADOFAI.Mod.Manager_x64.app.tar.gz",
    });
  });
  it("keeps each macOS archive with the build that produced it", () => {
    const sources = Object.fromEntries(
      selectArtifacts(files, "0.3.0").map(({ platform, source }) => [platform, source]),
    );
    expect(sources["darwin-aarch64"]).toStartWith("update-aarch64-apple-darwin/");
    expect(sources["darwin-x86_64"]).toStartWith("update-x86_64-apple-darwin/");
    const misplaced = files.map((path) =>
      path.replace("update-x86_64-apple-darwin/", "update-aarch64-apple-darwin/intel/"),
    );
    expect(() => selectArtifacts(misplaced, "0.3.0")).toThrow("darwin-aarch64");
  });
  it("gives each Linux package type its own update", () => {
    const urls = assetsOf(createManifest("0.3.0", "v0.3.0", "a/b", files, () => signature));
    expect(urls["linux-x86_64-deb"]).toBe("manager_amd64.deb");
    expect(urls["linux-x86_64-rpm"]).toBe("manager.x86_64.rpm");
    expect(() =>
      selectArtifacts(
        files.filter((path) => !path.includes("/rpm/")),
        "0.3.0",
      ),
    ).toThrow("linux-x86_64-rpm");
  });
  it("requires all three stamped Linux keys and never a plain Linux fallback", () => {
    const manifest = createManifest("0.3.0", "v0.3.0", "a/b", files, () => signature);
    expect(assetsOf(manifest)["linux-x86_64-appimage"]).toBe("manager.AppImage");
    expect(manifest.platforms).not.toHaveProperty("linux-x86_64");
    for (const format of ["appimage", "rpm", "deb"]) {
      expect(() => selectArtifacts(files.filter((path) => !path.includes(`/${format}/`)))).toThrow(
        `linux-x86_64-${format}`,
      );
    }
    manifest.platforms["linux-x86_64"] = manifest.platforms["linux-x86_64-appimage"];
    expect(() => verifyManifest(manifest, { tagName: "v0.3.0" })).toThrow("platform");
    delete manifest.platforms["linux-x86_64"];
    manifest.platforms["linux-x86_64-deb"] = manifest.platforms["linux-x86_64-appimage"];
    const assets = Object.values(manifest.platforms).map(({ url }) => ({
      name: url.split("/").at(-1),
      url,
      state: "uploaded",
      size: 1,
    }));
    expect(() => verifyManifest(manifest, { tagName: "v0.3.0", assets })).toThrow(
      "Incorrect format",
    );
  });
  it("rejects partial releases, duplicate artifacts, empty signatures and mismatched tags", () => {
    expect(() =>
      createManifest("0.3.0", "v0.3.0", "a/b", files.slice(2), () => signature),
    ).toThrow();
    expect(() =>
      createManifest(
        "0.3.0",
        "v0.3.0",
        "a/b",
        [
          ...files,
          "update-x86_64-pc-windows-msvc/nsis/extra.exe",
          "update-x86_64-pc-windows-msvc/nsis/extra.exe.sig",
        ],
        () => signature,
      ),
    ).toThrow();
    expect(() => createManifest("0.3.0", "v0.3.0", "a/b", files, () => " ")).toThrow();
    expect(() => createManifest("0.3.0", "v0.4.0", "a/b", files, () => signature)).toThrow();
    expect(() =>
      createManifest("0.3.0-beta.1", "v0.3.0-beta.1", "a/b", files, () => signature),
    ).toThrow();
  });
  it("rejects signatures without the announced version in their trusted comment", () => {
    for (const comment of [
      "timestamp:1\tfile:manager_amd64.deb",
      "timestamp:1\tfile:manager_amd64.deb\tversion:0.2.9",
      "timestamp:1\tfile:version:0.3.0",
    ]) {
      expect(() =>
        createManifest("0.3.0", "v0.3.0", "a/b", files, (path) =>
          path.endsWith(".deb.sig") ? signatureWithComment(comment) : signature,
        ),
      ).toThrow("signed version for linux-x86_64-deb");
    }
  });
  it("rejects uploaded manifests whose signature lost its version metadata", () => {
    const manifest = createManifest("0.3.0", "v0.3.0", "a/b", files, () => signature);
    manifest.platforms["darwin-aarch64"].signature = signatureWithComment("timestamp:1");
    expect(() => verifyManifest(manifest, { tagName: "v0.3.0", assets: [] })).toThrow(
      "signed version for darwin-aarch64",
    );
  });
  it("checks the repository version against the release tag", async () => {
    const version = Bun.TOML.parse(await Bun.file("Cargo.toml").text()).workspace.package.version;
    expect(validateVersions(process.cwd(), `v${version}`)).toBe(version);
    expect(() => validateVersions(process.cwd(), "v999.0.0")).toThrow();
  });
});

const gpuiFiles = [
  ...files,
  "update-aarch64-apple-darwin/AMM_aarch64.dmg",
  "update-aarch64-apple-darwin/AMM_aarch64.dmg.sig",
  "update-x86_64-apple-darwin/AMM_x64.dmg",
  "update-x86_64-apple-darwin/AMM_x64.dmg.sig",
].map((path) =>
  path.replace(
    "macos/ADOFAI Mod Manager.app",
    path.includes("aarch64") ? "AMM_aarch64.app" : "AMM_x64.app",
  ),
);

function gpui(inputs = gpuiFiles, sign = () => signature, readBytes = () => Buffer.from("abc")) {
  return createGpuiManifest("0.3.0", "v0.3.0", "owner/repo", inputs, sign, readBytes);
}

describe("GPUI and bridge release", () => {
  it("selects an exact os, arch and format and unwraps Tauri's signatures", () => {
    const manifest = gpui();
    expect(manifest.schema_version).toBe(1);
    expect(manifest.assets.map(({ os, arch, format }) => [os, arch, format])).toEqual([
      ["macos", "aarch64", "dmg"],
      ["macos", "x86_64", "dmg"],
      ["windows", "x86_64", "nsis"],
      ["linux", "x86_64", "deb"],
      ["linux", "x86_64", "rpm"],
      ["linux", "x86_64", "appimage"],
    ]);
    expect(manifest.assets[0]).toMatchObject({
      name: "AMM_aarch64.dmg",
      size: 3,
      signature: Buffer.from(signature, "base64").toString(),
      sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
      url: "https://github.com/owner/repo/releases/download/v0.3.0/AMM_aarch64.dmg",
    });
  });
  it("refuses bare Windows executables and misplaced architecture suffixes", () => {
    const replace = (from, to) => gpuiFiles.map((path) => path.replace(from, to));
    expect(() => gpui(replace("nsis/manager-setup.exe", "adofai-mod-manager.exe"))).toThrow("NSIS");
    expect(gpui(replace("nsis/manager-setup.exe", "AMM_x64-setup.exe")).assets[2].format).toBe(
      "nsis",
    );
    expect(() => gpui(replace("AMM_aarch64.dmg", "AMM_x64.dmg"))).toThrow("architecture");
  });
  it("fails closed on missing, empty, duplicate or wrongly signed packages", () => {
    expect(() => gpui(gpuiFiles.slice(0, -1))).toThrow("darwin-x86_64");
    expect(() => gpui([...gpuiFiles, ...gpuiFiles.slice(-2)])).toThrow("darwin-x86_64");
    expect(() => gpui(gpuiFiles, () => signatureWithComment("version:0.2.6"))).toThrow(
      "signed version",
    );
    expect(() => gpui(gpuiFiles, undefined, () => Buffer.alloc(0))).toThrow("Empty");
  });
  it("assembles both manifests from a full build and checks uploaded sizes and sidecars", () => {
    const dir = mkdtempSync(join(tmpdir(), "amm-release-"));
    try {
      const input = join(dir, "in"),
        output = join(dir, "out");
      for (const path of gpuiFiles) {
        mkdirSync(dirname(join(input, path)), { recursive: true });
        writeFileSync(join(input, path), path.endsWith(".sig") ? signature : "abc");
      }
      assembleRelease("0.3.0", "v0.3.0", "owner/repo", input, output, "notes");
      const parse = (name) => JSON.parse(readFileSync(join(output, name), "utf8"));
      const latest = parse("latest.json"),
        manifest = parse("gpui.json");
      expect(latest.notes).toBe(manifest.notes);
      expect(latest.pub_date).toBe(manifest.published_at);
      expect(latest.platforms["darwin-aarch64"].url).toEndWith("/AMM_aarch64.app.tar.gz");
      expect(latest.platforms["windows-x86_64"].url).toBe(manifest.assets[2].url);
      expect(latest.platforms["linux-x86_64"]).toBeUndefined();
      expect(readdirSync(output)).toHaveLength(10);
      const assets = readdirSync(output).map((name) => ({
        name,
        state: "uploaded",
        size: 3,
        url: `https://github.com/owner/repo/releases/download/untagged-test/${name}`,
      }));
      const release = { tagName: "v0.3.0", isDraft: true, assets };
      expect(verifyManifest(latest, release)).toBe(6);
      expect(() => verifyGpuiManifest(manifest, release)).toThrow("gpui.json.minisig");
      assets.push({ name: "gpui.json.minisig", size: 100, state: "uploaded" });
      expect(() => verifyGpuiManifest(manifest, release)).toThrow("latest.json.minisig");
      assets.push({ name: "latest.json.minisig", size: 100, state: "uploaded" });
      expect(verifyGpuiManifest(manifest, release)).toBe(6);
      expect(verifyDraft(latest, manifest, release)).toEqual({ legacyCount: 6, gpuiCount: 6 });
      expect(() => verifyDraft(latest, manifest, { ...release, isDraft: false })).toThrow("draft");
      expect(() => verifyDraft(latest, { ...manifest, notes: "different" }, release)).toThrow(
        "notes",
      );
      const mismatched = structuredClone(latest);
      mismatched.platforms["linux-x86_64-appimage"].signature =
        signatureWithComment("version:0.3.0");
      expect(() => verifyDraft(mismatched, manifest, release)).toThrow("Inconsistent");
      expect(() =>
        verifyGpuiManifest({ ...manifest, assets: manifest.assets.slice(1) }, release),
      ).toThrow("Missing GPUI");
      assets.find(({ name }) => name.endsWith("dmg")).size = 4;
      expect(() => verifyGpuiManifest(manifest, release)).toThrow("metadata mismatch");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
it("allows only guarded draft creation and verification in release CI", () => {
  const workflow = readFileSync(".github/workflows/release.yml", "utf8");
  expect(workflow).toContain(
    "github.event_name == 'workflow_dispatch' && github.ref_type == 'tag' && inputs.create_draft",
  );
  const calls = workflow
    .split(/\r?\n/)
    .filter((line) => line.includes("gh release "))
    .map((line) => line.trim());
  expect(calls).toEqual([
    'gh release create "$RELEASE_TAG" release-assets/* --verify-tag --draft --title "$RELEASE_TAG" --notes-file release-notes.md',
    'gh release view "$RELEASE_TAG" --json tagName,isDraft,assets > uploaded-release.json',
  ]);
  expect(workflow).toContain("jq -e '.isDraft == true'");
  expect(workflow).not.toContain("--draft=false");
  expect(workflow).not.toContain("test-updates");
});
