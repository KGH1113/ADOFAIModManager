import { describe, expect, it } from "bun:test";
import { readFileSync } from "node:fs";
import {
  createManifest,
  LAST_APPIMAGE_VERSION,
  linuxBundles,
  selectArtifacts,
  validateVersions,
} from "./prepare-update-release.mjs";
import { verifyManifest } from "./verify-update-release.mjs";

const files = [
  "update-aarch64-apple-darwin/macos/ADOFAI Mod Manager.app.tar.gz",
  "update-x86_64-apple-darwin/macos/ADOFAI Mod Manager.app.tar.gz",
  "update-x86_64-pc-windows-msvc/nsis/manager.exe",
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
      expect(verifyManifest(manifest, release)).toBe(5);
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
    expect(Object.keys(manifest.platforms)).toHaveLength(5);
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
  it("ships the AppImage under the plain Linux key only through the last AppImage release", () => {
    const last = LAST_APPIMAGE_VERSION;
    const signed = signatureWithComment(`timestamp:1\tfile:manager\tversion:${last}`);
    expect(assetsOf(createManifest(last, `v${last}`, "a/b", files, () => signed))).toMatchObject({
      "linux-x86_64": "manager.AppImage",
      "linux-x86_64-deb": "manager_amd64.deb",
    });
    expect(() =>
      createManifest(
        last,
        `v${last}`,
        "a/b",
        files.filter((path) => !path.includes("/appimage/")),
        () => signed,
      ),
    ).toThrow("linux-x86_64");
    // A later plain key would let AppImage installs overwrite themselves with a package.
    expect(
      assetsOf(createManifest("0.3.0", "v0.3.0", "a/b", files, () => signature)),
    ).not.toHaveProperty("linux-x86_64");
    expect(linuxBundles(last)).toBe("appimage,deb,rpm");
    expect(linuxBundles("0.2.7")).toBe("deb,rpm");
    expect(linuxBundles("0.10.0")).toBe("deb,rpm");
  });
  it("tells AppImage users the same last version the release ships", () => {
    const source = readFileSync("frontend/src/components/updates/appimage-migration.tsx", "utf8");
    expect(source).toContain(`LAST_APPIMAGE_VERSION = "${LAST_APPIMAGE_VERSION}"`);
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
  it("checks the repository version against the release tag", () => {
    const { version } = JSON.parse(readFileSync("package.json", "utf8"));
    expect(validateVersions(process.cwd(), `v${version}`)).toBe(version);
    expect(() => validateVersions(process.cwd(), "v999.0.0")).toThrow();
  });
});
