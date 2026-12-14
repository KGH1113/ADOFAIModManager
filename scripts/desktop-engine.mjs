import { execFileSync } from "node:child_process";
import { cpSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

export function minimumMacOS(rid) {
  if (rid === "osx-arm64") return "14.0";
  if (rid === "osx-x64") return "12.0";
}

export function publishEngine(rid) {
  const minimum = minimumMacOS(rid);
  const output = join(root, "build", `engine-${rid}`);
  execFileSync(
    "dotnet",
    [
      "publish",
      "Engine/NativeUmm.Cli/NativeUmm.Cli.csproj",
      "-c",
      "Release",
      "-r",
      rid,
      "-o",
      output,
      ...(minimum
        ? [`-p:AppleMinOSVersion=${minimum}`, `-p:SupportedOSPlatformVersion=${minimum}`]
        : []),
    ],
    { cwd: root, stdio: "inherit" },
  );
  return join(output, rid.startsWith("win") ? "UMMInstallerEngine.exe" : "UMMInstallerEngine");
}

// A newer .NET SDK can silently raise the deployment target. Check both
// actual binaries before packaging, even when the engine was supplied.
export function checkMachO(path, rid) {
  const minimum = minimumMacOS(rid);
  const actual = execFileSync("lipo", ["-archs", path], { encoding: "utf8" }).trim();
  if (actual !== (rid === "osx-arm64" ? "arm64" : "x86_64"))
    throw new Error(`Unexpected architecture ${actual} for ${path}`);
  const info = execFileSync("otool", ["-l", path], { encoding: "utf8" });
  const target =
    info.match(/LC_BUILD_VERSION[\s\S]*?minos ([\d.]+)/)?.[1] ??
    info.match(/LC_VERSION_MIN_MACOSX[\s\S]*?version ([\d.]+)/)?.[1];
  if (!target || target.localeCompare(`${minimum}.0`, "en", { numeric: true }) > 0)
    throw new Error(`${path} requires macOS ${target ?? "unknown"} (expected <= ${minimum})`);
  console.log(`${path} (${actual}, minimum macOS ${target})`);
}

export function copyPayload(directory, rid) {
  const payload = join(directory, "UMMPayload");
  cpSync(join(root, "Resources/UMMPayload"), payload, { recursive: true });
  if (!minimumMacOS(rid)) return;
  const harmony = readFileSync(join(payload, "0Harmony.dll"));
  for (const marker of [
    "0Harmony, Version=2.4.3.0",
    "MonoMod.Core, Version=1.3.6.0",
    "Arm64Arch",
    "exhelper_macos_arm64.dylib",
    "exhelper_macos_x86_64.dylib",
  ]) {
    if (!harmony.includes(Buffer.from(marker)))
      throw new Error(`Incompatible Harmony payload: ${marker}`);
  }
}
