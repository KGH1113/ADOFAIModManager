import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Runtime } from "@/api/app-api";
import { ApiProvider } from "@/api/app-api-provider";
import { ManagerProvider } from "@/app/manager-provider";
import i18n from "@/i18n/i18n";
import { createMockApi } from "@/mocks/create-mock-api";
import { useOperations } from "@/state/operations/operations-store";
import { AppImageMigration, AppImageNotice, DOWNLOAD_PAGE } from "./appimage-migration";

beforeEach(async () => {
  useOperations.setState({ label: null, error: null, notice: null });
  await i18n.changeLanguage("en");
});

function mount(runtime: Partial<Runtime>) {
  const api = createMockApi();
  api.desktop.runtime = async () => ({
    platform: "linux",
    version: "0.2.6",
    bundle: null,
    linuxPackage: null,
    ...runtime,
  });
  api.desktop.openUrl = vi.fn().mockResolvedValue(undefined);
  render(
    <QueryClientProvider
      client={new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: 0 } } })}
    >
      <ApiProvider api={api}>
        <ManagerProvider>
          <p>Workspace</p>
          <AppImageMigration />
          <AppImageNotice />
        </ManagerProvider>
      </ApiProvider>
    </QueryClientProvider>,
  );
  return api;
}

describe("AppImage migration", () => {
  it("asks AppImage users to reinstall with the package that suits their distribution", async () => {
    const api = mount({ bundle: "appimage", linuxPackage: "rpm" });
    await screen.findByRole("dialog", { name: "Switch to the deb or rpm package" });
    expect(screen.getByText(/Version 0\.2\.6 is the last AppImage update/)).toBeTruthy();
    expect(screen.getByText(/install the \.rpm file/)).toBeTruthy();
    fireEvent.click(screen.getAllByRole("button", { name: "Open download page" })[0]);
    await waitFor(() => expect(api.desktop.openUrl).toHaveBeenCalledWith(DOWNLOAD_PAGE));
    fireEvent.click(screen.getByRole("button", { name: "Later" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    // Settings keeps explaining why updates stopped after the dialog is dismissed.
    expect(screen.getByText(/doesn't receive updates after version 0\.2\.6/)).toBeTruthy();
  });
  it("names both packages when the distribution is unknown", async () => {
    mount({ bundle: "appimage", linuxPackage: null });
    await screen.findByText(/\.deb \(Ubuntu and Debian based\) or \.rpm/);
  });
  it("leaves package installs alone", async () => {
    mount({ bundle: "deb", linuxPackage: "deb" });
    await screen.findByText("Workspace");
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.queryByRole("button", { name: "Open download page" })).toBeNull();
  });
});
