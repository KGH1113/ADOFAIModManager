import { execFileSync } from "node:child_process";
import { chmodSync, cpSync, mkdirSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { checkMachO, copyPayload, minimumMacOS, publishEngine } from "./desktop-engine.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const target =
  process.env.AMM_TARGET ||
  execFileSync("rustc", ["--print", "host-tuple"], { encoding: "utf8" }).trim();
const targets = {
  "aarch64-apple-darwin": "osx-arm64",
  "x86_64-apple-darwin": "osx-x64",
  "x86_64-pc-windows-msvc": "win-x64",
  "aarch64-pc-windows-msvc": "win-arm64",
  "x86_64-unknown-linux-gnu": "linux-x64",
  "aarch64-unknown-linux-gnu": "linux-arm64",
};
const rid = targets[target];
if (!rid) throw new Error(`Unsupported desktop target: ${target}`);
const engine = publishEngine(rid);
if (minimumMacOS(rid)) checkMachO(engine, rid);
const profile = process.argv.includes("--release") ? "release" : "debug";
const directory = join(process.env.CARGO_TARGET_DIR || join(root, "target"), profile);
mkdirSync(directory, { recursive: true });
const binary = join(directory, basename(engine));
cpSync(engine, binary);
if (!rid.startsWith("win")) chmodSync(binary, 0o755);
copyPayload(directory, rid);
console.log(`Desktop resources ready: ${target}`);
