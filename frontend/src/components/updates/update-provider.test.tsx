import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { StrictMode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ApiProvider } from "@/api/app-api-provider";
import { ManagerProvider } from "@/app/manager-provider";
import i18n from "@/i18n/i18n";
import { createMockApi } from "@/mocks/create-mock-api";
import { useOperations } from "@/state/operations/operations-store";
import { usePreferences } from "@/state/preferences/preferences-store";
import { UpdateProvider, UpdateStatus } from "./update-provider";

beforeEach(async () => {
  useOperations.setState({ label: null, error: null, notice: null });
  usePreferences.setState({ autoUpdate: true });
  await i18n.changeLanguage("en");
});

function mount(api: ReturnType<typeof createMockApi>) {
  return render(
    <StrictMode>
      <QueryClientProvider
        client={new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: 0 } } })}
      >
        <ApiProvider api={api}>
          <ManagerProvider>
            <UpdateProvider>
              <p>Workspace</p>
              <UpdateStatus settings />
            </UpdateProvider>
          </ManagerProvider>
        </ApiProvider>
      </QueryClientProvider>
    </StrictMode>,
  );
}

describe("update interface", () => {
  it("checks once in Strict Mode and offers a manual check after startup", async () => {
    const api = createMockApi();
    api.updates.check = vi.fn().mockResolvedValue(null);
    mount(api);
    await screen.findByText("Workspace");
    expect(api.updates.check).toHaveBeenCalledOnce();
    expect(screen.getByText("You're up to date.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    await waitFor(() => expect(api.updates.check).toHaveBeenCalledTimes(2));
  });
  it("skips the startup check with automatic updates off and checks once they are turned on", async () => {
    usePreferences.setState({ autoUpdate: false });
    const api = createMockApi();
    api.updates.check = vi.fn().mockResolvedValue(null);
    mount(api);
    await screen.findByText("Workspace");
    expect(screen.queryByText("Checking for updates…")).toBeNull();
    expect(api.updates.check).not.toHaveBeenCalled();
    act(() => usePreferences.getState().setAutoUpdate(true));
    await waitFor(() => expect(api.updates.check).toHaveBeenCalledOnce());
    await screen.findByText("You're up to date.");
    // The startup screen belongs to launch only; turning updates on never blocks the app.
    expect(screen.getByText("Workspace")).toBeTruthy();
  });
  it("remembers the choice and treats older preferences as opted in", async () => {
    usePreferences.getState().setAutoUpdate(false);
    const saved = JSON.parse(localStorage.getItem("adofai-mod-manager.preferences.v1") ?? "{}");
    expect(saved.state.autoUpdate).toBe(false);
    localStorage.setItem(
      "adofai-mod-manager.preferences.v1",
      JSON.stringify({ state: { completed: true, language: "en" }, version: 1 }),
    );
    await usePreferences.persist.rehydrate();
    expect(usePreferences.getState().autoUpdate).toBe(true);
  });
  it("asks before installing a startup update and mentions the password for packages", async () => {
    const api = createMockApi();
    api.desktop.runtime = async () => ({
      platform: "linux",
      version: "0.2.6",
      bundle: "rpm",
      linuxPackage: "rpm",
    });
    api.updates.check = vi.fn().mockResolvedValue({ version: "0.3.0", notes: "Fixed mod import." });
    api.updates.install = vi.fn().mockResolvedValue(undefined);
    mount(api);
    const dialog = await screen.findByRole("dialog", { name: "A new version is available" });
    expect(dialog.textContent).toContain("Install version 0.3.0 and restart the app?");
    await screen.findByText("You may be asked for an administrator password during installation.");
    expect(dialog.textContent).toContain("Fixed mod import.");
    expect(api.updates.install).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Update and restart" }));
    await screen.findByText("Installing the update and restarting…");
    expect(api.updates.install).toHaveBeenCalledOnce();
  });
  it("opens the app with a restart button when the startup prompt is declined", async () => {
    const api = createMockApi();
    api.updates.check = vi.fn().mockResolvedValue({ version: "0.3.0", notes: "" });
    api.updates.install = vi.fn().mockResolvedValue(undefined);
    mount(api);
    await screen.findByRole("dialog", { name: "A new version is available" });
    expect(
      screen.queryByText("You may be asked for an administrator password during installation."),
    ).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Update later" }));
    await screen.findByText("Workspace");
    expect(screen.getByText("Version 0.3.0 is ready.")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Update and restart" })).toBeTruthy();
    expect(api.updates.install).not.toHaveBeenCalled();
  });
  it("shows a deferred download, release notes, and a restart button locked during mod operations", async () => {
    const api = createMockApi();
    let finishDownload!: () => void;
    api.updates.check = vi.fn().mockResolvedValue({ version: "0.3.0", notes: "Fixed mod import." });
    api.updates.download = () =>
      new Promise<void>((resolve) => {
        finishDownload = resolve;
      });
    api.updates.install = vi.fn().mockRejectedValue(new Error("permission denied"));
    mount(api);
    await screen.findByText("Downloading version 0.3.0…");
    fireEvent.click(screen.getByRole("button", { name: "Update later" }));
    await screen.findByText("Workspace");
    await act(async () => finishDownload());
    expect(screen.getByText("Version 0.3.0 is ready.")).toBeTruthy();
    expect(screen.getByText("Fixed mod import.")).toBeTruthy();
    act(() => useOperations.setState({ label: "Installing mod" }));
    expect(
      (screen.getByRole("button", { name: "Update and restart" }) as HTMLButtonElement).disabled,
    ).toBe(true);
    act(() => useOperations.setState({ label: null }));
    fireEvent.click(screen.getByRole("button", { name: "Update and restart" }));
    await screen.findByText("Couldn't complete the update. Please try again.");
    expect(useOperations.getState().label).toBeNull();
    expect(api.updates.install).toHaveBeenCalledOnce();
  });
});
