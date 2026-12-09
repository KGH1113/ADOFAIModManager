import type { Installation, InstallationAction } from "@/models/installation/installation-model";

export interface ExecuteOptions {
  /** Runs this one install with administrator rights (Windows only). */
  elevated?: boolean;
  /**
   * Steam's launch option for UnityDoorstop: `{ accountId }` writes it (the app closed Steam
   * first), `false` leaves it for the person to paste, and leaving it out writes it only
   * when Steam happens to be closed.
   */
  launchOption?: { accountId?: string | null } | false;
  /** The Steam account the person picked, so the response reads that account's option. */
  accountId?: string | null;
}

export interface InstallationApi {
  /** `accountId` reads the launch option of the Steam account the person picked. */
  load(gamePath: string | null, accountId?: string | null): Promise<Installation>;
  /** Only whether ADOFAI is running; cheap enough to poll. */
  isGameRunning(): Promise<boolean>;
  /** Only whether Steam is running, polled while it quits. */
  isSteamRunning(): Promise<boolean>;
  execute(
    gamePath: string,
    action: InstallationAction,
    options?: ExecuteOptions,
  ): Promise<Installation>;
  /** Writes only Steam's launch option; Steam has to be closed. */
  setLaunchOption(gamePath: string, accountId?: string | null): Promise<Installation>;
}
