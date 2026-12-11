import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { ApiProvider } from "@/api/app-api-provider";
import { ManagerProvider } from "@/app/manager-provider";
import { useRecommendations } from "@/hooks/mods/use-recommendations";
import i18n from "@/i18n/i18n";
import { createMockApi } from "@/mocks/create-mock-api";
import { useOperations } from "@/state/operations/operations-store";
import { usePreferences } from "@/state/preferences/preferences-store";
import { RecommendationStep } from "./recommendation-step";

const gamePath = "/Preview/ADanceOfFireAndIce.app";

beforeEach(async () => {
  useOperations.setState({ label: null, error: null, notice: null });
  usePreferences.setState({ gamePath, welcomeOpen: false });
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue();
  vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
  await i18n.changeLanguage("en");
});

it.each(["jrp", "chatter", "effects"] as const)(
  "keeps installation and navigation in their own slots throughout %s setup",
  async (kind) => {
    const api = createMockApi();
    await api.installation.execute(gamePath, "install");
    let finishDownload = () => {};
    const downloading = new Promise<void>((resolve) => {
      finishDownload = resolve;
    });
    const download = api.catalog.download;
    vi.spyOn(api.catalog, "download").mockImplementationOnce(async (...args) => {
      await downloading;
      return download(...args);
    });
    const next = vi.fn();
    function Step() {
      return <RecommendationStep kind={kind} flow={useRecommendations()} next={next} />;
    }
    const cache = new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: 0 } } });
    render(
      <QueryClientProvider client={cache}>
        <ApiProvider api={api}>
          <ManagerProvider>
            <Step />
          </ManagerProvider>
        </ApiProvider>
      </QueryClientProvider>,
    );

    const user = userEvent.setup();
    const install = screen.getByRole<HTMLButtonElement>("button", { name: "Install" });
    const navigate = screen.getByRole<HTMLButtonElement>("button", { name: "Skip" });
    const installSlot = install.parentElement;
    const navigationSlot = navigate.parentElement;
    expect(installSlot).not.toBe(navigationSlot);
    expect(installSlot?.nextElementSibling).toBe(navigationSlot);
    try {
      await waitFor(() => expect(install.disabled).toBe(false));
      await user.click(install);
      expect(await screen.findByRole("status")).toBeTruthy();
      expect(install.disabled).toBe(true);
      expect(navigate.disabled).toBe(true);
    } finally {
      finishDownload();
    }

    await waitFor(() => expect(navigate.disabled).toBe(false));
    expect(screen.getByRole("button", { name: "Continue" })).toBe(navigate);
    expect(navigate.parentElement).toBe(navigationSlot);
    expect(screen.getByRole("button", { name: "Installed" })).toBe(install);
    expect(install.parentElement).toBe(installSlot);
    await user.click(install);
    expect(next).not.toHaveBeenCalled();
    await user.click(navigate);
    expect(next).toHaveBeenCalledOnce();
  },
);
