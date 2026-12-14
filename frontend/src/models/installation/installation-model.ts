import type { AppModDto, EngineResponseDto, InstalledModDto } from "@/schemas/engine/engine-schema";
import { mapLaunch, mapLaunchResult } from "./launch-option";
import { shortVersion } from "./umm-update-failure";
export type InstalledMod = InstalledModDto;
export type AppMod = AppModDto;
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
  const doorstopInstalled = !!dto.status?.doorstopInstalled;
  // On macOS and Linux Doorstop's files are installed before Steam's launch option starts them.
  const installed = !!dto.status?.managerInstalled && (injection !== "none" || doorstopInstalled);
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
    doorstopInstalled,
    /** Only status, install and launch option responses carry it; see keepLaunch. */
    launch: mapLaunch(dto.launch),
    launchResult: mapLaunchResult(dto.launchOptionResult),
    /** False when the old assembly patch could only be removed in place, not restored. */
    gameFilesRestored: dto.gameFilesRestored ?? true,
    /** The old assembly patch still starts UMM until Steam's launch option is in. */
    assemblyPatchKept: dto.status?.assemblyPatchKept ?? dto.assemblyPatchKept ?? false,
    mods: dto.mods.filter((mod) => mod.installed),
    /**
     * Mods that UMM's own macOS installer put inside the app bundle. Most ADOFAI mods expect the
     * game folder's Mods, and UMM loads the bundle's only while that one is empty.
     */
    appMods: dto.appMods,
    /** What a move of those mods did; only its own response carries it. */
    appModsMove: dto.appModsMove ?? null,
    log: dto.log,
  };
}

/** Mod responses leave out Steam's launch status; keep the last one instead of losing it. */
export function keepLaunch(previous: Installation | undefined, next: Installation): Installation {
  return next.launch || !previous?.launch ? next : { ...next, launch: previous.launch };
}

/** "0.32.5 → 0.33.5", or only the new version when the installed one is unknown or the same. */
export function describeUmmUpdate(installation: Pick<Installation, "version" | "bundledVersion">) {
  const next = installation.bundledVersion ?? "";
  const current = installation.version;
  return current && current !== next && /^\d/.test(current)
    ? `${shortVersion(current)} → ${shortVersion(next)}`
    : shortVersion(next);
}
