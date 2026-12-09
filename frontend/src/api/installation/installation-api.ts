import type { Installation, InstallationAction } from "@/models/installation/installation-model";
export interface InstallationApi {
  load(gamePath: string | null): Promise<Installation>;
  /** `elevated` runs this one install with administrator rights (Windows only). */
  execute(
    gamePath: string,
    action: InstallationAction,
    options?: { elevated?: boolean },
  ): Promise<Installation>;
}
