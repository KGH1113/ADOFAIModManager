import type { Installation, InstallationAction } from "@/models/installation/installation-model";
export interface InstallationApi {
  load(gamePath: string | null): Promise<Installation>;
  /** Only whether ADOFAI is running; cheap enough to poll. */
  isGameRunning(): Promise<boolean>;
  /** `elevated` runs this one install with administrator rights (Windows only). */
  execute(
    gamePath: string,
    action: InstallationAction,
    options?: { elevated?: boolean },
  ): Promise<Installation>;
}
