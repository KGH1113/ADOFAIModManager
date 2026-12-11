import type { LaunchDto } from "@/schemas/engine/engine-schema";

export type LaunchState = LaunchDto["state"];

export interface SteamAccount {
  id: string;
  /** The Steam profile name, or the login name when Steam did not keep one. */
  name: string;
  accountName: string | null;
  mostRecent: boolean;
  hasGame: boolean;
  /** Steam's cached profile picture, a data URI, when it has one. */
  avatar: string | null;
}

/**
 * Whether Steam starts ADOFAI through UnityDoorstop. macOS and Linux need a launch option;
 * Windows does not, so `required` is false there.
 */
export interface LaunchInfo {
  required: boolean;
  proton: boolean;
  state: LaunchState;
  steamFound: boolean;
  steamRunning: boolean;
  accounts: SteamAccount[];
  selectedAccount: string | null;
  accountAmbiguous: boolean;
  /** What Steam has now for ADOFAI, when it could be read. */
  current: string | null;
  /** The whole launch option to paste in Steam, the person's own options included. */
  option: string | null;
  /** Why AMM cannot write it itself (engine LaunchOptionReason), or null when it can. */
  reason: string | null;
}

/** What an install or a launch option request did (engine LaunchOptionOutcome). */
export type LaunchOutcome = "set" | "manual" | "skipped" | "notRequired";
export interface LaunchResult {
  outcome: LaunchOutcome;
  reason: string | null;
}

export function mapLaunch(dto: LaunchDto | undefined): LaunchInfo | null {
  if (!dto) return null;
  return {
    required: dto.required,
    proton: dto.proton,
    state: dto.state,
    steamFound: dto.steamFound,
    steamRunning: dto.steamRunning,
    accounts: dto.accounts.map((account) => ({
      id: account.id,
      name: account.personaName || account.accountName || account.id,
      accountName: account.accountName ?? null,
      mostRecent: account.mostRecent,
      hasGame: account.hasGame,
      avatar: account.avatar ?? null,
    })),
    selectedAccount: dto.selectedAccount ?? null,
    accountAmbiguous: dto.accountAmbiguous,
    current: dto.current ?? null,
    option: dto.option ?? null,
    reason: dto.reason ?? null,
  };
}

export function mapLaunchResult(
  dto: { outcome: string; reason?: string | null } | undefined,
): LaunchResult | null {
  if (!dto) return null;
  const outcomes: LaunchOutcome[] = ["set", "manual", "skipped", "notRequired"];
  return {
    outcome: (outcomes as string[]).includes(dto.outcome)
      ? (dto.outcome as LaunchOutcome)
      : "manual",
    reason: dto.reason ?? null,
  };
}

/** True when the update or install has to deal with Steam's launch option first. */
export function needsLaunchOption(launch: LaunchInfo | null | undefined) {
  return !!launch?.required && launch.state !== "set";
}

/** AMM can write the option once Steam is closed (and an account is chosen when asked). */
export function canWriteLaunchOption(launch: LaunchInfo | null | undefined) {
  return (
    needsLaunchOption(launch) &&
    (launch?.reason == null || launch.reason === "steam_account_ambiguous")
  );
}

const manualReasons = new Set([
  "steam_not_found",
  "steam_account_ambiguous",
  "steam_account_missing",
  "steam_config_unreadable",
  "steam_config_unwritable",
  "steam_option_conflict",
]);

/** The i18n key that explains why the person has to paste the option themselves. */
export function manualReasonKey(reason: string | null | undefined) {
  if (reason === "skipped") return "launch.manual.reason.skipped";
  return manualReasons.has(reason ?? "")
    ? `launch.manual.reason.${reason}`
    : "launch.manual.reason.steam_config_unreadable";
}

/** The two values AMM writes itself: the Proton override and the quoted path to this game's run.sh. */
const AMM_VALUES = [/WINEDLLOVERRIDES="winhttp=n,b"/, /"(?:[^"\\]|\\.)*\/run\.sh"/];

/**
 * Whether the launch option AMM will write keeps anything of the person's own, beside AMM's
 * value and %command%. Switching runtimes replaces AMM's old value, which is not theirs.
 */
export function keepsOwnOptions(option: string | null | undefined) {
  let rest = option ?? "";
  for (const value of AMM_VALUES) rest = rest.replace(value, " ");
  return rest.replace("%command%", " ").trim().length > 0;
}
