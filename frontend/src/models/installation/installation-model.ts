import type { EngineResponseDto, InstalledModDto } from "@/schemas/engine/engine-schema";
import { shortVersion } from "./umm-update-failure";
export type InstalledMod = InstalledModDto;
export type Installation = ReturnType<typeof mapInstallation>;
export type InstallationAction = "install" | "repair" | "update" | "remove" | "restore";
const injectionMethods = ["none", "assembly", "doorstop", "both"] as const;
export type InjectionMethod = (typeof injectionMethods)[number];
function readInjection(value: string | null | undefined, hookInstalled: boolean | undefined) {
  return value && (injectionMethods as readonly string[]).includes(value)
    ? (value as InjectionMethod)
    : hookInstalled
      ? "assembly"
      : "none";
}
export function mapInstallation(dto: EngineResponseDto) {
  const injection = readInjection(dto.status?.injectionMethod, dto.status?.hookInstalled);
  const installed = injection !== "none" && !!dto.status?.managerInstalled;
  return {
    detected: dto.detected,
    gamePath: dto.status?.appPath ?? null,
    gameRoot: dto.status?.gameRoot ?? null,
    modsPath: dto.status?.modsPath ?? null,
    injection,
    installed,
    version: dto.status?.managerVersion ?? null,
    bundledVersion: dto.bundledVersion ?? null,
    // The engine compares the game's UnityModManager and Harmony with the bundled payload.
    updateAvailable: installed && dto.ummUpdateAvailable,
    hasBackup: dto.status?.hasBackup ?? false,
    warning: dto.status?.warning ?? null,
    steamBranch: dto.status?.steamBranch ?? null,
    alphaInstalled: dto.status?.alphaInstalled ?? false,
    gameRunning: dto.gameRunning,
    mods: dto.mods.filter((mod) => mod.installed),
    log: dto.log,
  };
}

/** "0.32.5 → 0.33.5", or only the new version when the installed one is unknown or the same. */
export function describeUmmUpdate(installation: Pick<Installation, "version" | "bundledVersion">) {
  const next = installation.bundledVersion ?? "";
  const current = installation.version;
  return current && current !== next && /^\d/.test(current)
    ? `${shortVersion(current)} → ${shortVersion(next)}`
    : shortVersion(next);
}
