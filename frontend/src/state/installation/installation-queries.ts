import { type QueryClient, queryOptions } from "@tanstack/react-query";
import type { InstallationApi } from "@/api/installation/installation-api";
import type { Installation } from "@/models/installation/installation-model";
import { useUmmUpdateStore } from "./umm-update-store";
export const installationKey = (path: string | null) => ["installation", path] as const;

export async function loadInstallation(api: InstallationApi, path: string | null) {
  const { accountId, accountPath } = useUmmUpdateStore.getState();
  if (!accountId || !accountPath) return api.load(path, null);
  if (path === accountPath) return api.load(path, accountId);

  // Auto-detection can resolve to a different Steam library after a refresh.
  const status = await api.load(path, null);
  if (status.gamePath !== accountPath || status.launch?.selectedAccount === accountId)
    return status;
  return api.load(accountPath, accountId);
}

export const installationQuery = (api: InstallationApi, path: string | null) =>
  queryOptions({
    queryKey: installationKey(path),
    queryFn: () => loadInstallation(api, path),
    staleTime: 15_000,
    retry: 1,
  });

export const gameRunningKey = ["game-running"] as const;
/** How often the app checks whether ADOFAI has started or quit while the window is visible. */
export const GAME_RUNNING_POLL_MS = 2_000;

/**
 * Writes whether ADOFAI is running into the cached status, which every page reads.
 * Returns whether the value changed.
 */
export function setGameRunning(cache: QueryClient, path: string | null, running: boolean) {
  const key = installationKey(path);
  const status = cache.getQueryData<Installation>(key);
  if (!status || status.gameRunning === running) return false;
  cache.setQueryData(key, { ...status, gameRunning: running });
  return true;
}
