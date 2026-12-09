import { ApiError, type EngineFailure, errorMessage } from "@/shared/errors/api-error";

/** Engine install failure codes (Engine InstallFailureCode) plus the desktop app's own. */
export type UmmFailureCode =
  | "game_running"
  | "controlled_folder_access"
  | "access_denied"
  | "app_management"
  | "file_in_use"
  | "disk_full"
  | "game_not_found"
  | "game_files_invalid"
  | "app_files_missing"
  | "launch_unverified"
  | "steam_running"
  | "loader_conflict"
  | "engine_timeout"
  | "elevation_cancelled"
  | "unknown";

const engineCodes = new Set<string>([
  "game_running",
  "controlled_folder_access",
  "access_denied",
  "app_management",
  "file_in_use",
  "disk_full",
  "game_not_found",
  "game_files_invalid",
  "app_files_missing",
  "launch_unverified",
  "steam_running",
  "loader_conflict",
  "unknown",
]);

/**
 * What the game is left with: nothing changed, every change put back,
 * some changes left in place, or not known because the engine never answered.
 */
export type UmmFailureState = "unchanged" | "restored" | "partial" | "unknown";

export interface UmmFailure extends Omit<EngineFailure, "code"> {
  code: UmmFailureCode;
  state: UmmFailureState;
  at: Date;
}

/**
 * Reads a failed update. Engine failures carry a code; the desktop process
 * rejects with "code: message" strings for problems before the engine answers.
 */
export function toUmmFailure(error: unknown, at = new Date()): UmmFailure {
  if (error instanceof ApiError && error.failure) {
    const code = engineCodes.has(error.failure.code ?? "")
      ? (error.failure.code as UmmFailureCode)
      : error.code === "game_running"
        ? "game_running"
        : "unknown";
    return {
      ...error.failure,
      code,
      state:
        error.failure.rolledBack === true
          ? "restored"
          : error.failure.rolledBack === false
            ? "partial"
            : "unchanged",
      at,
    };
  }
  const message = errorMessage(error);
  const prefix = /^([a-z_]+):\s*/.exec(message);
  const desktopCode = prefix?.[1];
  const code: UmmFailureCode =
    desktopCode === "engine_timeout"
      ? "engine_timeout"
      : desktopCode === "elevation_cancelled"
        ? "elevation_cancelled"
        : desktopCode === "engine_missing" || desktopCode === "engine_start_failed"
          ? "app_files_missing"
          : message === "game_running"
            ? "game_running"
            : "unknown";
  return {
    code,
    message,
    path: null,
    detail: message,
    rolledBack: null,
    drive: null,
    freeBytes: null,
    requiredBytes: null,
    // The engine may have stopped part way; only a status refresh can tell.
    state: code === "elevation_cancelled" ? "unchanged" : "unknown",
    at,
  };
}

export type UmmFailureAction =
  | "retry"
  | "elevated"
  | "windowsSecurity"
  | "appManagement"
  | "openGameFolder"
  | "steamVerify"
  | "chooseGame"
  | "refresh"
  | "downloadPage"
  | "copyDetails"
  | "contact";

export interface UmmFailureGuide {
  /** i18n prefix: `${key}.title`, `.toast`, `.reason` and `.step1`…`.stepN`. */
  key: string;
  steps: number;
  /** The last action is the primary one. */
  actions: UmmFailureAction[];
  /** Values for the reason text, when it has any. */
  values: Record<string, string>;
  /** Reason key to use when the specific values are unknown. */
  reasonKey: string;
}

function guide(
  id: string,
  steps: number,
  actions: UmmFailureAction[],
  values: Record<string, string> = {},
  reason = "reason",
): UmmFailureGuide {
  const key = `umm.failure.${id}`;
  return { key, steps, actions, values, reasonKey: `${key}.${reason}` };
}

export function formatBytes(bytes: number) {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))}KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)}MB`;
  return `${(bytes / 1024 / 1024 / 1024).toFixed(1)}GB`;
}

/** Picks what to tell the player for a failure on this platform ("windows", "macos", "linux"). */
export function guideFor(failure: UmmFailure, platform: string): UmmFailureGuide {
  switch (failure.code) {
    case "controlled_folder_access":
      return guide("controlled_folder_access", 4, ["retry", "windowsSecurity"]);
    case "access_denied":
      if (platform === "windows") return guide("access_denied_windows", 2, ["retry", "elevated"]);
      if (platform === "macos") return guide("access_denied_macos", 2, ["retry", "openGameFolder"]);
      return guide("access_denied_linux", 2, ["retry", "openGameFolder"]);
    case "app_management":
      return guide("app_management", 3, ["appManagement"]);
    case "file_in_use":
      return guide("file_in_use", 2, ["retry"]);
    case "disk_full":
      return failure.freeBytes !== null && failure.requiredBytes !== null && failure.drive
        ? guide("disk_full", 2, ["retry"], {
            drive: failure.drive,
            free: formatBytes(failure.freeBytes),
            required: formatBytes(failure.requiredBytes),
          })
        : guide("disk_full", 2, ["retry"], {}, "reasonPlain");
    case "game_not_found":
      return guide("game_not_found", 2, ["retry", "chooseGame"]);
    case "game_files_invalid":
      return guide("game_files_invalid", 3, ["retry", "steamVerify"]);
    case "app_files_missing":
      return guide("app_files_missing", 2, ["downloadPage"]);
    case "launch_unverified":
      return guide("launch_unverified", 3, ["retry"]);
    case "steam_running":
      return guide(platform === "linux" ? "steam_running_linux" : "steam_running", 2, ["retry"]);
    case "loader_conflict":
      return guide("loader_conflict", 3, ["retry", "openGameFolder"], {
        file: failure.path?.split(/[\\/]/).pop() || "run.sh",
      });
    case "engine_timeout":
      return guide("engine_timeout", 2, ["retry", "refresh"]);
    case "elevation_cancelled":
      return guide("elevation_cancelled", 1, ["retry", "elevated"]);
    default:
      return guide("unknown", 2, ["copyDetails", "contact", "retry"]);
  }
}

/** "0.32.5.0" → "0.32.5"; versions that are not dotted numbers stay as they are. */
export function shortVersion(version: string | null | undefined) {
  if (!version) return "";
  return /^\d+(\.\d+)*$/.test(version) ? version.replace(/(\.\d+\.\d+)\.0$/, "$1") : version;
}
