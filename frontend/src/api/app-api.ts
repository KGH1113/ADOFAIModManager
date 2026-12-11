import type { CatalogApi } from "./catalog/catalog-api";
import type { ElementNoteApi } from "./element-note/element-note-api";
import type { InstallationApi } from "./installation/installation-api";
import type { LogsApi } from "./logs/logs-api";
import type { ModsApi } from "./mods/mods-api";
import type { UpdateApi } from "./updates/update-api";
export interface Runtime {
  platform: string;
  /** CPU architecture, e.g. "x86_64" or "aarch64". */
  arch?: string | null;
  version: string;
  /** How this copy was installed, e.g. "appimage", "deb", "rpm", "nsis" or "app". */
  bundle: string | null;
  /** The Linux package that suits this distribution, when there is a clear choice. */
  linuxPackage: "deb" | "rpm" | null;
}
export type SystemLink =
  | "steam_verify"
  | "steam_exit"
  | "steam_open"
  | "steam_run"
  | "windows_security"
  | "windows_threat"
  | "app_management";
export interface DesktopApi {
  runtime(): Promise<Runtime>;
  chooseGame(platform: string): Promise<string | null>;
  chooseArchive(): Promise<string | null>;
  openUrl(url: string): Promise<void>;
  /**
   * Opens one of the fixed settings pages or Steam actions that error guidance points to. A Steam
   * action goes to the Steam that owns `gamePath` when it is given (Flatpak Steam on Linux).
   */
  openSystemLink(target: SystemLink, gamePath?: string | null): Promise<void>;
  reveal(path: string): Promise<void>;
  onFiles(handler: (paths: string[]) => void): Promise<() => void>;
}
export interface AppApi {
  updates: UpdateApi;
  installation: InstallationApi;
  mods: ModsApi;
  elementNote: ElementNoteApi;
  catalog: CatalogApi;
  logs: LogsApi;
  desktop: DesktopApi;
}
