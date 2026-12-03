import { describe, expect, it } from "bun:test";
import { readFileSync } from "node:fs";
import { createManifest, selectArtifacts, validateVersions } from "./prepare-update-release.mjs";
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
      selectArtifacts(files).map(({ platform, source }) => [platform, source]),
    );
    expect(sources["darwin-aarch64"]).toStartWith("update-aarch64-apple-darwin/");
    expect(sources["darwin-x86_64"]).toStartWith("update-x86_64-apple-darwin/");
    const misplaced = files.map((path) =>
      path.replace("update-x86_64-apple-darwin/", "update-aarch64-apple-darwin/intel/"),
    );
    expect(() => selectArtifacts(misplaced)).toThrow("darwin-aarch64");
  });
  it("gives each Linux package type its own update and keeps the plain key on the AppImage", () => {
    const urls = Object.fromEntries(
      Object.entries(
        createManifest("0.3.0", "v0.3.0", "a/b", files, () => signature).platforms,
      ).map(([platform, { url }]) => [platform, url.split("/").at(-1)]),
    );
    expect(urls["linux-x86_64"]).toBe("manager.AppImage");
    expect(urls["linux-x86_64-deb"]).toBe("manager_amd64.deb");
    expect(urls["linux-x86_64-rpm"]).toBe("manager.x86_64.rpm");
    expect(() => selectArtifacts(files.filter((path) => !path.includes("/rpm/")))).toThrow(
      "linux-x86_64-rpm",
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
      "timestamp:1\tfile:manager.AppImage",
      "timestamp:1\tfile:manager.AppImage\tversion:0.2.9",
      "timestamp:1\tfile:version:0.3.0",
    ]) {
      expect(() =>
        createManifest("0.3.0", "v0.3.0", "a/b", files, (path) =>
          path.endsWith(".AppImage.sig") ? signatureWithComment(comment) : signature,
        ),
      ).toThrow("signed version for linux-x86_64");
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
