import { execFileSync } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  cpSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { copyPayload, publishEngine } from "./desktop-engine.mjs";

export const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
export const product = "ADOFAI Mod Manager";
export const executable = "adofai-mod-manager";
export const icon = join(root, "resources/AppIconMaster.png");

export function packageDesktop(os, build) {
  if (process.platform !== os || process.arch !== "x64") throw new Error(`Requires ${os} x64`);
  const { values } = parseArgs({
    options: Object.fromEntries(
      ["binary", "version", "out", "engine"].map((key) => [key, { type: "string" }]),
    ),
  });
  const version =
    values.version ??
    JSON.parse(
      execFileSync("cargo", ["metadata", "--locked", "--no-deps", "--format-version", "1"], {
        cwd: root,
        encoding: "utf8",
      }),
    ).packages.find((pkg) => pkg.name === executable)?.version;
  if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) throw new Error("Expected --version X.Y.Z");
  const windows = os === "win32";
  const rid = windows ? "win-x64" : "linux-x64";
  const out = resolve(values.out ?? join(root, "build", rid, version));
  mkdirSync(out, { recursive: true });
  if (readdirSync(out).length) throw new Error(`Expected empty output directory: ${out}`);
  const suffix = windows ? ".exe" : "";
  const binary = resolve(
    values.binary ??
      join(process.env.CARGO_TARGET_DIR || join(root, "target"), "release", executable + suffix),
  );
  const engine = values.engine ? resolve(values.engine) : publishEngine(rid);
  const stage = mkdtempSync(join(out, ".stage-"));
  function populate(bin, resources) {
    mkdirSync(bin, { recursive: true });
    mkdirSync(resources, { recursive: true });
    for (const [source, name] of [
      [binary, executable],
      [engine, "UMMInstallerEngine"],
    ]) {
      const target = join(bin, name + suffix);
      copyFileSync(source, target);
      if (!windows) chmodSync(target, 0o755);
    }
    copyPayload(resources, rid);
    cpSync(join(root, "resources/ThirdPartyNotices"), join(resources, "ThirdPartyNotices"), {
      recursive: true,
    });
  }
  try {
    build({ stage, out, version, populate });
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
}
