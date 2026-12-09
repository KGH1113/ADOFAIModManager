import { z } from "zod";
import type { EngineGateway } from "@/api/engine/engine-gateway";
import { mapInstallation } from "@/models/installation/installation-model";
import type { DesktopClient } from "@/shared/clients/desktop-client";
import type { InstallationApi } from "./installation-api";
export function createInstallationApi(
  engine: EngineGateway,
  client: DesktopClient,
): InstallationApi {
  return {
    load: async (gamePath, accountId) =>
      mapInstallation(await engine("status", gamePath, accountId ? { accountId } : {})),
    isGameRunning: async () => z.boolean().parse(await client.invoke("game_running")),
    isSteamRunning: async () => z.boolean().parse(await client.invoke("steam_running")),
    execute: async (gamePath, action, options) => {
      const launch = options?.launchOption;
      const accountId = (typeof launch === "object" && launch.accountId) || options?.accountId;
      return mapInstallation(
        // Every install writes the bundled payload, so an update is a plain install.
        await engine(
          action === "repair" || action === "update" ? "install" : action,
          gamePath,
          {
            forcePayload: action === "repair",
            ...(launch === undefined ? {} : { launchOption: launch }),
            ...(accountId ? { accountId } : {}),
          },
          { elevated: options?.elevated },
        ),
      );
    },
    setLaunchOption: async (gamePath, accountId) =>
      mapInstallation(await engine("setlaunchoption", gamePath, accountId ? { accountId } : {})),
  };
}
