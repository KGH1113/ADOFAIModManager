import { z } from "zod";

const keyArray = z.array(z.number().int().min(0).max(0x10fff));

export const installedModSchema = z.object({
  id: z.string(),
  name: z.string(),
  version: z.string(),
  path: z.string(),
  status: z.string(),
  installed: z.boolean(),
  enabled: z.boolean(),
  managerVersion: z.string().nullish(),
  homePage: z.string().nullish(),
  requirements: z
    .array(z.object({ id: z.string(), version: z.string().nullish(), state: z.string() }))
    .default([]),
});
/** A mod folder that UMM's own macOS installer put inside the app bundle. */
export const appModSchema = z.object({
  folder: z.string(),
  id: z.string(),
  name: z.string(),
  version: z.string(),
  /** The game folder's Mods already has this mod, so its copy stays and this one is kept aside. */
  alreadyInstalled: z.boolean(),
});
export const inspectionSchema = z.object({
  id: z.string(),
  name: z.string(),
  version: z.string(),
  alreadyInstalled: z.boolean(),
});
export const steamAccountSchema = z.object({
  id: z.string(),
  accountName: z.string().nullish(),
  personaName: z.string().nullish(),
  mostRecent: z.boolean().default(false),
  hasGame: z.boolean().default(false),
  /** Steam's cached profile picture as a data URI. */
  avatar: z.string().startsWith("data:image/").nullish(),
});
/** Steam's launch option, which UnityDoorstop needs on macOS and Linux (including Proton). */
export const launchSchema = z.object({
  required: z.boolean(),
  proton: z.boolean().default(false),
  state: z.enum(["notRequired", "set", "missing", "unknown"]).catch("unknown"),
  steamFound: z.boolean().default(false),
  steamRunning: z.boolean().default(false),
  accounts: z.array(steamAccountSchema).default([]),
  selectedAccount: z.string().nullish(),
  accountAmbiguous: z.boolean().default(false),
  current: z.string().nullish(),
  option: z.string().nullish(),
  reason: z.string().nullish(),
});
export const engineResponseSchema = z.object({
  ok: z.boolean(),
  ummShortcut: z
    .object({ keyCode: z.string().min(1), modifiers: z.number().int().min(0).max(7) })
    .optional(),
  detected: z.boolean(),
  error: z.string().nullish(),
  errorCode: z.string().nullish(),
  errorPath: z.string().nullish(),
  errorDetail: z.string().nullish(),
  rolledBack: z.boolean().nullish(),
  drive: z.string().nullish(),
  freeBytes: z.number().nullish(),
  requiredBytes: z.number().nullish(),
  gameRunning: z.boolean().default(false),
  bundledVersion: z.string().nullish(),
  ummUpdateAvailable: z.boolean().default(false),
  steamRunning: z.boolean().nullish(),
  bundledDoorstopVersion: z.string().nullish(),
  launch: launchSchema.optional(),
  launchOptionResult: z.object({ outcome: z.string(), reason: z.string().nullish() }).optional(),
  gameFilesRestored: z.boolean().nullish(),
  assemblyPatchKept: z.boolean().nullish(),
  status: z
    .object({
      gameRoot: z.string().optional(),
      appPath: z.string().optional(),
      managedPath: z.string().optional(),
      modsPath: z.string().optional(),
      processArch: z.string().optional(),
      gameArch: z.string().optional(),
      hookInstalled: z.boolean().optional(),
      injectionMethod: z.enum(["none", "assembly", "doorstop", "both"]).optional(),
      managerInstalled: z.boolean().optional(),
      managerVersion: z.string().nullish(),
      hasBackup: z.boolean().optional(),
      doorstopInstalled: z.boolean().optional(),
      assemblyPatchKept: z.boolean().optional(),
      doorstopVersion: z.string().nullish(),
      backupPath: z.string().optional(),
      warning: z.string().nullish(),
      steamBranch: z.string().nullish(),
      alphaInstalled: z.boolean().default(false),
    })
    .optional(),
  mods: z.array(installedModSchema).default([]),
  appMods: z.array(appModSchema).default([]),
  appModsMove: z.object({ moved: z.number().int(), kept: z.number().int() }).optional(),
  log: z.array(z.object({ level: z.string(), message: z.string() })).default([]),
  logText: z.string().optional(),
  logExists: z.boolean().optional(),
  logPath: z.string().optional(),
  modInspection: inspectionSchema.optional(),
  preset: z.tuple([z.boolean(), z.boolean(), z.boolean()]).optional(),
  keyBindings: z
    .object({
      style: z.union([z.literal(4), z.literal(8), z.literal(10), z.literal(12), z.literal(16)]),
      layouts: z.object({
        4: keyArray.length(4),
        8: keyArray.length(8),
        10: keyArray.length(10),
        12: keyArray.length(12),
        16: keyArray.length(16),
      }),
    })
    .optional(),
});
export type EngineResponseDto = z.infer<typeof engineResponseSchema>;
export type InstalledModDto = z.infer<typeof installedModSchema>;
export type AppModDto = z.infer<typeof appModSchema>;
export type LaunchDto = z.infer<typeof launchSchema>;
