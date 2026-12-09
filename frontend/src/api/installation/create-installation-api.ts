import type { EngineGateway } from "@/api/engine/engine-gateway";
import { mapInstallation } from "@/models/installation/installation-model";
import type { InstallationApi } from "./installation-api";
export function createInstallationApi(engine: EngineGateway): InstallationApi {
  return {
    load: async (gamePath) => mapInstallation(await engine("status", gamePath)),
    execute: async (gamePath, action, options) =>
      mapInstallation(
        // Every install writes the bundled payload, so an update is a plain install.
        await engine(
          action === "repair" || action === "update" ? "install" : action,
          gamePath,
          { forcePayload: action === "repair" },
          options,
        ),
      ),
  };
}
