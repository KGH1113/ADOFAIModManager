import type { AppApi } from "@/api/app-api";
import { mapCatalogDetail, mapCatalogMod, tufDownloadUrl } from "@/models/catalog/catalog-model";
import type { AppMod, Installation, InstalledMod } from "@/models/installation/installation-model";
import type { LaunchInfo } from "@/models/installation/launch-option";
import {
  copyKeyLayouts,
  defaultKeyLayouts,
  type JrpKeyBindings,
} from "@/models/onboarding/key-bindings";
import { type RecommendedMod, recommendations } from "@/models/onboarding/onboarding-model";
import { ApiError } from "@/shared/errors/api-error";

type PreviewMod = RecommendedMod & { version: string };
const previewVersions: Record<string, string> = {
  element: "1.6.0",
  jalib: "1.0.0.45 beta45",
  jrp: "1.5.2.0",
  keyboardchatterblocker: "0.1.3",
  tufhelperlite: "0.1.9",
  tufhelper: "3.1.1",
  "enhanced-countdown": "0.2.3",
  bettercalibration: "1.2.2.0",
  youtubestream: "1.0.5",
  enhancedeffectremover: "1.7.0",
  adofaiipc: "0.4.1",
};
// Explicit development-only preview. No native command or filesystem operation is performed.
const PREVIEW_AVATAR = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" fill="#2f4a6b"/><circle cx="32" cy="25" r="12" fill="#9ec5f0"/><rect x="12" y="42" width="40" height="26" rx="13" fill="#9ec5f0"/></svg>',
)}`;
/** A failed update as the engine reports it, for previewing each error guide. */
function previewFailure(code: string) {
  const managed = "/Preview/ADanceOfFireAndIce.app/Contents/Resources/Data/Managed";
  if (code === "game_running") return new ApiError("game_running", "game_running");
  const desktop: Record<string, string> = {
    engine_timeout: "engine_timeout: The installation engine timed out.",
    elevation_cancelled: "elevation_cancelled: The operation was canceled by the user.",
  };
  if (desktop[code]) return new Error(desktop[code]);
  return new ApiError("Preview failure", "operation_failed", {
    code,
    message: "Preview failure",
    path:
      code === "game_files_invalid"
        ? `${managed}/UnityEngine.CoreModule.dll`
        : `${managed}/UnityModManager/0Harmony.dll`,
    detail: `UnauthorizedAccessException: Access to the path '${managed}/UnityModManager/0Harmony.dll' is denied.`,
    rolledBack: true,
    drive: code === "disk_full" ? "/" : null,
    freeBytes: code === "disk_full" ? 2_200_000 : null,
    requiredBytes: code === "disk_full" ? 10_300_000 : null,
  });
}
/** A mod folder in the preview game: installed in Mods, or inside the app bundle. */
function previewMod(id: string, version: string): InstalledMod {
  return {
    id,
    name: id,
    version,
    path: `/Preview/Mods/${id}`,
    status: "installed",
    installed: true,
    enabled: true,
    requirements: [],
  };
}
/**
 * Mods UMM's own macOS installer left inside the app bundle. "empty" has none in the game
 * folder's Mods yet; "mixed" has some there too, one of them also inside the app.
 */
export type MockAppMods = "empty" | "mixed";
const previewAppMods: Record<MockAppMods, { installed: InstalledMod[]; bundle: InstalledMod[] }> = {
  empty: {
    installed: [],
    bundle: [
      previewMod("AdofaiTweaks", "2.6.4"),
      previewMod("EditorHelper", "2.1.0"),
      previewMod("JALib", "1.0.0.46"),
      previewMod("KeyViewer", "3.6.1"),
      previewMod("Overlayer", "3.27.0"),
    ],
  },
  mixed: {
    installed: [
      previewMod("JALib", "1.0.0.46"),
      previewMod("JipperResourcePack", "1.5.2.0"),
      previewMod("KeyViewer", "3.6.1"),
    ],
    bundle: [
      previewMod("EditorHelper", "2.1.0"),
      previewMod("JALib", "1.0.0.45"),
      previewMod("Overlayer", "3.27.0"),
    ],
  },
};
/**
 * How the preview treats Steam's launch option. "windows" needs none. "steam" is macOS:
 * Steam runs and has to quit while AMM writes the option. `accounts` above 1 asks which
 * account, `stuck` keeps Steam from quitting, and `reason` makes AMM unable to write it.
 */
export interface MockLaunch {
  mode: "windows" | "steam";
  accounts?: number;
  stuck?: boolean;
  reason?: string | null;
  /** How long Steam takes to quit or start; tests use 0. */
  delayMs?: number;
}
// `outdatedUmm` starts with the UMM 0.32.5 that earlier app versions installed.
// `ummFailure` makes the first install, repair or update fail with that engine code.
// `restoreInexact` reports that the old patch came out without a clean backup.
// `appMods` puts mods inside the app bundle; `moveFailure` makes the first move of them fail.
export function createMockApi({
  outdatedUmm = false,
  ummFailure = null,
  launch: launchMode = { mode: "windows" },
  restoreInexact = false,
  platform = "macos",
  appMods = null,
  moveFailure = null,
}: {
  outdatedUmm?: boolean;
  ummFailure?: string | null;
  launch?: MockLaunch;
  restoreInexact?: boolean;
  /** The platform the app reports; the browser preview passes "windows" with &launch=windows. */
  platform?: "windows" | "macos" | "linux";
  appMods?: MockAppMods | null;
  moveFailure?: string | null;
} = {}): AppApi {
  let failNext = ummFailure;
  let moveFailNext = moveFailure;
  let bundle = appMods ? [...previewAppMods[appMods].bundle] : [];
  const bundleMods = (mods: InstalledMod[]): AppMod[] =>
    bundle.map((mod) => ({
      folder: mod.id,
      id: mod.id,
      name: mod.name,
      version: mod.version,
      alreadyInstalled: mods.some((installed) => installed.id === mod.id),
    }));
  let runningChecks = 0;
  const unix = launchMode.mode === "steam";
  let steamRunning = unix;
  let optionSet = false;
  let gameUntil = 0;
  const STEAM_DELAY_MS = launchMode.delayMs ?? 1_200;
  const later = (ms: number, act: () => void) => setTimeout(act, ms);
  const launchInfo = (accountId?: string | null): LaunchInfo => {
    const accounts = Array.from({ length: launchMode.accounts ?? 1 }, (_, index) => ({
      id: String(index + 1),
      name: index === 0 ? "Planet" : `Planet ${index + 1}`,
      accountName: index === 0 ? "planet" : `planet${index + 1}`,
      mostRecent: (launchMode.accounts ?? 1) === 1,
      hasGame: index === 0,
      // The first account has a cached Steam picture; the others show their initial.
      avatar: index === 0 ? PREVIEW_AVATAR : null,
    }));
    const ambiguous = !accountId && accounts.length > 1;
    const unknown =
      ambiguous || (launchMode.reason && launchMode.reason !== "steam_option_conflict");
    return {
      required: unix,
      proton: false,
      state: !unix ? "notRequired" : unknown ? "unknown" : optionSet ? "set" : "missing",
      steamFound: !unix || launchMode.reason !== "steam_not_found",
      steamRunning,
      accounts: unix ? accounts : [],
      selectedAccount: unix && !ambiguous ? (accountId ?? "1") : null,
      accountAmbiguous: unix && ambiguous,
      current: unix ? "" : null,
      option: unix ? '"/Preview/run.sh" %command%' : null,
      reason: unix ? (ambiguous ? "steam_account_ambiguous" : (launchMode.reason ?? null)) : null,
    };
  };
  // The engine notes the missing UMM settings file until an install writes it.
  const configMissing = "UnityModManager/Config.xml missing; install/repair will create it.";
  let game: Installation = {
    detected: true,
    gamePath: "/Preview/ADanceOfFireAndIce.app",
    gameRoot: "/Preview",
    modsPath: "/Preview/Mods",
    installed: outdatedUmm,
    injection: outdatedUmm ? "assembly" : "none",
    version: outdatedUmm ? "0.32.5.0" : null,
    bundledVersion: "0.34.2.0",
    updateAvailable: outdatedUmm,
    hasBackup: outdatedUmm,
    warning: outdatedUmm ? null : configMissing,
    steamBranch: "public",
    alphaInstalled: false,
    gameRunning: false,
    doorstopInstalled: false,
    launch: launchInfo(),
    launchResult: null,
    gameFilesRestored: !restoreInexact,
    assemblyPatchKept: false,
    mods: appMods ? [...previewAppMods[appMods].installed] : [],
    appMods: [],
    appModsMove: null,
    log: [],
  };
  game.appMods = bundleMods(game.mods);
  const steamRunningError = () =>
    new ApiError("Steam is running.", "operation_failed", {
      code: "steam_running",
      message: "Steam is running, so it would overwrite the launch option when it quits.",
      path: "/Preview",
      detail: "InstallFailure: Steam is running.",
      rolledBack: null,
      drive: null,
      freeBytes: null,
      requiredBytes: null,
    });
  const items: PreviewMod[] = Object.values(recommendations).map((item) => ({
    ...item,
    version: previewVersions[item.slug],
  }));
  const catalog = items.map((item, index) =>
    mapCatalogMod({
      id: index + 1,
      slug: item.slug,
      name: item.name,
      version: item.version,
      description: item.name,
      creatorUsername: "Preview",
      sourceUploadedAt: new Date(1_790_000_000_000 - index).toISOString(),
      isPinned: index < 3,
      likes: 3 + index,
      downloadCount: 119 + index * 17,
      tags: [
        {
          id: item.slug === "jalib" ? 6 : 2,
          name: item.slug === "jalib" ? "Dependency" : "Quality Of Life",
          color: "#70ff9b",
        },
      ],
    }),
  );
  const historicalItems: PreviewMod[] = ["0.1.2", "0.1.1"].map((version) => ({
    ...recommendations.chatter,
    version,
  }));
  let current: PreviewMod = items[1];
  let keyBindings: JrpKeyBindings = { style: 10, layouts: copyKeyLayouts(defaultKeyLayouts) };
  let ummShortcut = { keyCode: "F10", modifiers: 1 };
  const archives = new Map<string, PreviewMod>();
  const resolveArchive = (source: { token?: string }) =>
    source.token ? (archives.get(source.token) ?? current) : current;
  let elementNoteKeys: { tab: string | null; layouts: Record<string, string[]> } = {
    tab: null,
    layouts: {},
  };
  return {
    elementNote: {
      loadKeys: async () => structuredClone(elementNoteKeys),
      saveKeys: async (tab, keys) => {
        elementNoteKeys = { tab, layouts: { ...elementNoteKeys.layouts, [tab]: [...keys] } };
      },
    },
    updates: {
      check: async () => null,
      download: async () => {},
      install: async () => {},
    },
    installation: {
      load: async (_, accountId) => ({
        ...game,
        launch: launchInfo(accountId),
        launchResult: null,
        gameRunning: runningChecks > 0 || Date.now() < gameUntil,
      }),
      isGameRunning: async () => {
        // A previewed "game running" failure clears at the next running check.
        if (runningChecks > 0) runningChecks -= 1;
        return runningChecks > 0 || Date.now() < gameUntil;
      },
      isSteamRunning: async () => steamRunning,
      execute: async (_, action, options) => {
        const installing = action === "install" || action === "repair" || action === "update";
        if (installing && failNext) {
          const failure = previewFailure(failNext);
          if (failNext === "game_running") runningChecks = 1;
          failNext = null;
          throw failure;
        }
        const asked = !!options?.launchOption;
        if (unix && installing && asked && steamRunning && !optionSet) throw steamRunningError();
        const writes =
          unix &&
          installing &&
          !launchMode.reason &&
          options?.launchOption !== false &&
          !steamRunning &&
          (asked || !launchInfo().accountAmbiguous);
        if (writes) optionSet = true;
        // Like the engine, keep the old assembly patch until Steam's launch option is in.
        const kept =
          unix &&
          installing &&
          !optionSet &&
          (game.injection === "assembly" || game.assemblyPatchKept);
        game = {
          ...game,
          installed: installing,
          injection: kept
            ? "assembly"
            : installing
              ? !unix || optionSet
                ? "doorstop"
                : "none"
              : "none",
          doorstopInstalled: installing,
          assemblyPatchKept: kept,
          version: "0.34.2.0",
          updateAvailable: kept,
          hasBackup: true,
          warning: installing ? null : configMissing,
        };
        return {
          ...game,
          launch: launchInfo((options?.launchOption || undefined)?.accountId ?? options?.accountId),
          launchResult: !unix
            ? { outcome: "notRequired", reason: null }
            : optionSet
              ? { outcome: "set", reason: null }
              : launchMode.reason
                ? { outcome: "manual", reason: launchMode.reason }
                : { outcome: "skipped", reason: null },
        };
      },
      setLaunchOption: async (_, accountId) => {
        if (steamRunning && !launchMode.reason) throw steamRunningError();
        if (!launchMode.reason) optionSet = true;
        game = {
          ...game,
          injection: optionSet ? "doorstop" : game.injection,
          assemblyPatchKept: optionSet ? false : game.assemblyPatchKept,
          updateAvailable: optionSet ? false : game.updateAvailable,
        };
        return {
          ...game,
          launch: launchInfo(accountId),
          launchResult: optionSet
            ? { outcome: "set", reason: null }
            : { outcome: "manual", reason: launchMode.reason ?? null },
        };
      },
    },
    mods: {
      loadUmmShortcut: async () => ({ ...ummShortcut }),
      saveUmmShortcut: async (_, shortcut) => {
        ummShortcut = { ...shortcut };
        return { ...ummShortcut };
      },
      configureOnboarding: async () => {},
      loadJrpKeys: async () => ({ ...keyBindings, layouts: copyKeyLayouts(keyBindings.layouts) }),
      saveJrpKeys: async (_, keys, style) => {
        keyBindings = { style, layouts: { ...keyBindings.layouts, [style]: [...keys] } };
        return { ...keyBindings, layouts: copyKeyLayouts(keyBindings.layouts) };
      },
      inspect: async (_, source) => {
        current = resolveArchive(source);
        return {
          id: current.installedId,
          name: current.name,
          version: current.version,
          alreadyInstalled: game.mods.some((mod) => mod.id === current.installedId),
        };
      },
      install: async (_, source) => {
        current = resolveArchive(source);
        game = {
          ...game,
          mods: [
            ...game.mods.filter((mod) => mod.id !== current.installedId),
            {
              id: current.installedId,
              name: current.name,
              version: current.version,
              path: `/Preview/Mods/${current.installedId}`,
              status: "installed",
              installed: true,
              enabled: true,
              requirements: [],
            },
          ],
        };
        game.appMods = bundleMods(game.mods);
        return { ...game };
      },
      setEnabled: async (_, id, enabled) => {
        game = {
          ...game,
          mods: game.mods.map((mod) => (mod.id === id ? { ...mod, enabled } : mod)),
        };
        return { ...game };
      },
      remove: async (_, target) => {
        const mods = game.mods.filter((mod) => mod.id !== target.id);
        game = { ...game, mods, appMods: bundleMods(mods) };
        return { ...game };
      },
      moveAppMods: async () => {
        let moved = 0;
        let kept = 0;
        const move = (mod: InstalledMod) => {
          if (game.mods.some((installed) => installed.id === mod.id)) kept += 1;
          else {
            game = { ...game, mods: [...game.mods, mod] };
            moved += 1;
          }
          bundle = bundle.filter((item) => item !== mod);
        };
        if (moveFailNext) {
          const code = moveFailNext;
          moveFailNext = null;
          if (code === "game_running") {
            runningChecks = 1;
            throw new ApiError("game_running", "game_running");
          }
          // Like the engine: the mods moved before the failure stay moved.
          const first = bundle.find((mod) => !game.mods.some((item) => item.id === mod.id));
          if (first) move(first);
          game = { ...game, appMods: bundleMods(game.mods) };
          throw new ApiError("Preview failure", "operation_failed", {
            code,
            message: "Preview failure",
            path: `/Preview/ADanceOfFireAndIce.app/Mods/${bundle[0]?.id ?? "Mods"}`,
            detail: "IOException: Access to the path is denied.",
            rolledBack: first ? false : null,
            drive: null,
            freeBytes: null,
            requiredBytes: null,
          });
        }
        for (const mod of [...bundle]) move(mod);
        game = { ...game, appMods: [] };
        return { ...game, appModsMove: { moved, kept } };
      },
      loadPreset: async () => [true, true, false],
      savePreset: async (_, _id, _kind, values) => values,
    },
    catalog: {
      list: async () => catalog,
      details: async (id) => {
        const item = catalog.find((mod) => mod.id === id);
        if (!item) throw new Error("Unknown preview mod");
        const versions = [
          item.version,
          ...historicalItems.filter((mod) => mod.slug === id).map((mod) => mod.version),
        ].map((version, index) => ({
          id: index + 1,
          version,
          notes: index ? `Release ${version}` : "Latest release",
          releasedAt: new Date(item.uploadedAt - index * 86_400_000).toISOString(),
          source: "hosted",
        }));
        return {
          ...mapCatalogDetail({
            id: 1,
            slug: id,
            name: item.name,
            version: item.version,
            versions,
            latestVersion: versions[0],
          }),
          ...item,
        };
      },
      download: async (url) => {
        const item = [...items, ...historicalItems].find(
          (item) => tufDownloadUrl(item.slug, item.version) === url,
        );
        if (!item) throw new Error("Unknown preview archive");
        const token = crypto.randomUUID();
        archives.set(token, item);
        return token;
      },
      cancel: async () => {},
      discard: async (token) => {
        archives.delete(token);
      },
    },
    logs: {
      load: async () => ({
        exists: true,
        text: "[Preview] Game started\n[Preview] Unity Mod Manager loaded\n[Preview] No errors",
        path: "/Preview/Player.log",
      }),
    },
    desktop: {
      runtime: async () => ({
        platform,
        arch: "aarch64",
        version: "0.2.1",
        bundle: null,
        linuxPackage: null,
      }),
      chooseGame: async () => game.gamePath,
      chooseArchive: async () => "/Preview/mod.zip",
      openUrl: async () => {},
      openSystemLink: async (target) => {
        if (target === "steam_exit" && !launchMode.stuck)
          later(STEAM_DELAY_MS, () => (steamRunning = false));
        if (target === "steam_open") later(STEAM_DELAY_MS, () => (steamRunning = true));
        if (target === "steam_run") {
          later(STEAM_DELAY_MS, () => (steamRunning = true));
          later(STEAM_DELAY_MS * 2, () => (gameUntil = Date.now() + 20_000));
        }
      },
      reveal: async () => {},
      onFiles: async () => () => {},
    },
  };
}
