import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ApiProvider } from "@/api/app-api-provider";
import i18n from "@/i18n/i18n";
import { createMockApi } from "@/mocks/create-mock-api";
import { initialGameLaunchState, useGameLaunchStore } from "@/state/installation/game-launch-store";
import { initialUmmUpdateState, useUmmUpdateStore } from "@/state/installation/umm-update-store";
import { initialAppModsState, useAppModsStore } from "@/state/mods/app-mods-store";
import { useOperations } from "@/state/operations/operations-store";
import { usePreferences } from "@/state/preferences/preferences-store";
import { AppRoot } from "./app-root";
import { ManagerProvider } from "./manager-provider";

beforeEach(async () => {
  localStorage.clear();
  useOperations.setState({ label: null, error: null, notice: null });
  useUmmUpdateStore.setState(initialUmmUpdateState);
  useAppModsStore.setState(initialAppModsState);
  useGameLaunchStore.setState(initialGameLaunchState);
  usePreferences.setState({
    hydrated: true,
    language: "en",
    page: "install",
    gamePath: null,
    completed: false,
    welcomeSeen: false,
    welcomeOpen: true,
    settingsOpen: false,
    autoUpdate: true,
    onboarding: { step: "experience", readyBack: "experience" },
  });
  await i18n.changeLanguage("en");
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue();
  vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
});
function mount(api = createMockApi()) {
  const cache = new QueryClient({
    defaultOptions: { queries: { retry: false, retryDelay: 0, gcTime: 0 } },
  });
  render(
    <QueryClientProvider client={cache}>
      <ApiProvider api={api}>
        <ManagerProvider>
          <AppRoot />
        </ManagerProvider>
      </ApiProvider>
    </QueryClientProvider>,
  );
  return api;
}
describe("desktop user journeys", () => {
  it.each([false, true])(
    "only starts on welcome for unfinished legacy preferences with completed=%s",
    async (completed) => {
      const gamePath = "/Preview/ADanceOfFireAndIce.app";
      localStorage.setItem(
        "adofai-mod-manager.preferences.v1",
        JSON.stringify({ state: { completed, gamePath, language: "en" }, version: 1 }),
      );
      await usePreferences.persist.rehydrate();
      mount();
      if (!completed)
        expect(await screen.findByRole("heading", { name: "ADOFAI Mod Manager" })).toBeTruthy();
      expect(usePreferences.getState()).toMatchObject({
        completed,
        gamePath,
        language: "en",
        welcomeOpen: !completed,
        welcomeSeen: true,
        onboarding: { step: "welcome" },
      });
      if (!completed) {
        expect(screen.queryByTestId("app-settings")).toBeNull();
        const user = userEvent.setup();
        await user.click(screen.getByRole("button", { name: "Continue" }));
        await screen.findByTestId("experience-returning");
      } else {
        expect(screen.queryByRole("heading", { name: "ADOFAI Mod Manager" })).toBeNull();
      }
    },
  );

  it("shows welcome once even when closed before completion, and allows manual replay", async () => {
    usePreferences.persist.clearStorage();
    await usePreferences.persist.rehydrate();
    expect(usePreferences.getState()).toMatchObject({
      welcomeOpen: true,
      welcomeSeen: true,
      completed: false,
    });
    await usePreferences.persist.rehydrate();
    expect(usePreferences.getState()).toMatchObject({
      welcomeOpen: false,
      welcomeSeen: true,
      completed: false,
    });
    usePreferences.getState().replay();
    expect(usePreferences.getState().welcomeOpen).toBe(true);
    await usePreferences.persist.rehydrate();
    expect(usePreferences.getState().welcomeOpen).toBe(false);
  });

  it.each([
    ["tuf", ["tuf", "tufLite"]],
    ["more", ["countdown", "calibration", "youtube", "effects"]],
  ] as const)("installs all remaining mods on the %s screen", async (step, keys) => {
    const api = createMockApi();
    await api.installation.execute("/Preview/ADanceOfFireAndIce.app", "install");
    usePreferences.setState({ onboarding: { step, readyBack: "experience" } });
    mount(api);
    const user = userEvent.setup();
    const first = await screen.findByTestId(`install-${keys[0]}`);
    await waitFor(() => expect(first.hasAttribute("disabled")).toBe(false));
    await user.click(first);
    await waitFor(() => expect(first.textContent).toBe("Installed"));
    const download = vi.spyOn(api.catalog, "download");
    const all = screen.getByRole("button", { name: "Install all" });
    await waitFor(() => expect(all.hasAttribute("disabled")).toBe(false));
    await user.click(all);
    await screen.findByRole("button", { name: "All installed" });
    for (const key of keys)
      expect(screen.getByTestId(`install-${key}`).textContent).toBe("Installed");
    expect(download).toHaveBeenCalledTimes(step === "tuf" ? 1 : 4);
    expect(screen.getByRole("button", { name: "All installed" }).hasAttribute("disabled")).toBe(
      true,
    );
    expect(screen.getByRole("button", { name: "Continue" }).hasAttribute("disabled")).toBe(false);
  });
  it("stops install all on failure and retries the remaining TUF mods", async () => {
    const api = createMockApi();
    await api.installation.execute("/Preview/ADanceOfFireAndIce.app", "install");
    const download = vi.spyOn(api.catalog, "download").mockRejectedValueOnce(new Error("offline"));
    usePreferences.setState({ onboarding: { step: "tuf", readyBack: "experience" } });
    mount(api);
    const user = userEvent.setup();
    const all = await screen.findByRole("button", { name: "Install all" });
    await waitFor(() => expect(all.hasAttribute("disabled")).toBe(false));
    await user.click(all);
    await waitFor(() => expect(useOperations.getState().error).toBe("offline"));
    expect(download).toHaveBeenCalledTimes(1);
    await user.keyboard("{Escape}");
    await waitFor(() => expect(all.hasAttribute("disabled")).toBe(false));
    await user.click(all);
    await screen.findByRole("button", { name: "All installed" });
    expect(download).toHaveBeenCalledTimes(3);
  });
  it("shows both TUF previews and keeps setup details and independent installs available", async () => {
    const api = createMockApi();
    await api.installation.execute("/Preview/ADanceOfFireAndIce.app", "install");
    usePreferences.setState({ onboarding: { step: "tuf", readyBack: "experience" } });
    mount(api);
    const user = userEvent.setup();
    const lite = await screen.findByTestId("install-tufLite");
    await waitFor(() => expect(lite.hasAttribute("disabled")).toBe(false));
    expect(document.querySelectorAll("video")).toHaveLength(2);
    expect(screen.queryByRole("tablist")).toBeNull();
    expect(screen.queryByRole("button", { name: "TUFHelperLite setup details" })).toBeNull();
    expect(screen.queryByText(/ADOFAI IPC/)).toBeNull();
    await user.click(screen.getByRole("button", { name: "TUFHelper setup details" }));
    expect((await screen.findByRole("dialog")).textContent).toContain("Level Info");
    await user.keyboard("{Escape}");
    await user.click(await screen.findByTestId("install-tufLite"));
    await waitFor(() =>
      expect(screen.getByTestId("install-tufLite").textContent).toBe("Installed"),
    );
    await user.click(await screen.findByTestId("install-tuf"));
    await waitFor(() => expect(screen.getByTestId("install-tuf").textContent).toBe("Installed"));
    expect(document.querySelectorAll("video")).toHaveLength(2);
    expect(screen.getByTestId("install-tuf").textContent).toBe("Installed");
    expect(screen.getByTestId("install-tufLite").textContent).toBe("Installed");
  });
  it("checks installed mods against TUF and downloads updates through the import confirmation", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi();
    await api.installation.execute(path, "install");
    await api.mods.install(path, { path: "/Preview/mod.zip" });
    const list = api.catalog.list;
    const catalog = vi
      .spyOn(api.catalog, "list")
      .mockImplementation(async () =>
        (await list()).map((mod) => (mod.id === "jrp" ? { ...mod, version: "2.0" } : mod)),
      );
    const download = vi.spyOn(api.catalog, "download");
    const install = vi.spyOn(api.mods, "install");
    const inspect = api.mods.inspect;
    vi.spyOn(api.mods, "inspect").mockImplementation(async (game, source) => ({
      ...(await inspect(game, source)),
      version: "2.0",
    }));
    act(() =>
      usePreferences.setState({
        welcomeOpen: false,
        completed: true,
        page: "mods",
        gamePath: path,
      }),
    );
    mount(api);
    const user = userEvent.setup();
    const check = await screen.findByRole("button", { name: "Check for updates" });
    await waitFor(() => expect(check.hasAttribute("disabled")).toBe(false));
    expect(catalog).not.toHaveBeenCalled();
    await user.click(check);
    await screen.findByText("Updates available: 1");
    await user.click(screen.getByRole("button", { name: "Update JipperResourcePack" }));
    await screen.findByRole("dialog", { name: "Confirm mod installation" });
    expect(download).toHaveBeenCalled();
    expect(install).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Install" }));
    await waitFor(() => expect(install).toHaveBeenCalledWith(path, { token: expect.any(String) }));
  });
  it("offers the UMM update in a toast and updates from it", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi({ outdatedUmm: true });
    const execute = vi.spyOn(api.installation, "execute");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" }));
    mount(api);
    const user = userEvent.setup();
    const toast = await screen.findByRole("status", { name: "UMM update" });
    expect(within(toast).getByText("A UMM update is available")).toBeTruthy();
    expect(within(toast).getByText("0.32.5 → 0.34.2")).toBeTruthy();
    await user.click(within(toast).getByRole("button", { name: "Update" }));
    await waitFor(() => expect(execute).toHaveBeenCalledWith(path, "update", { elevated: false }));
    expect(await screen.findByText("UMM is up to date")).toBeTruthy();
    expect(useOperations.getState().notice).toBeNull();
  });
  it("hides the toast on the install tab, where the card asks for the update", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi({ outdatedUmm: true });
    const execute = vi.spyOn(api.installation, "execute");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" }));
    mount(api);
    const user = userEvent.setup();
    await screen.findByRole("status", { name: "UMM update" });
    act(() => usePreferences.setState({ page: "install" }));
    await waitFor(() => expect(screen.queryByRole("status", { name: "UMM update" })).toBeNull());
    expect(await screen.findByRole("heading", { name: "UMM needs an update." })).toBeTruthy();
    expect(screen.getByText(/New version 0\.34\.2/)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Update UMM" }));
    await waitFor(() => expect(execute).toHaveBeenCalledWith(path, "update", { elevated: false }));
    await screen.findByRole("button", { name: "Reinstall" });
    expect(screen.queryByRole("heading", { name: "UMM needs an update." })).toBeNull();
    expect(useOperations.getState().notice).toBe("umm.update.done");
    act(() => usePreferences.setState({ page: "mods" }));
    expect(screen.queryByRole("status", { name: "UMM update" })).toBeNull();
  });
  it("offers to move the mods inside the app from a toast and moves them", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi({ appMods: "empty" });
    const move = vi.spyOn(api.mods, "moveAppMods");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "logs" }));
    mount(api);
    const user = userEvent.setup();
    const toast = await screen.findByRole("status", { name: "Mods inside the app" });
    expect(within(toast).getByText("5 mods are inside the app")).toBeTruthy();
    await user.click(within(toast).getByRole("button", { name: "Move" }));
    const dialog = await screen.findByRole("dialog", { name: "Move 5 mods to the game folder" });
    expect(within(dialog).getAllByRole("listitem")).toHaveLength(5);
    expect(within(dialog).getAllByText("Moves")).toHaveLength(5);
    expect(within(dialog).queryByText("Already there")).toBeNull();
    expect(within(dialog).getByText("…/ADanceOfFireAndIce.app/Mods")).toBeTruthy();
    expect(within(dialog).getByText("/Preview/Mods")).toBeTruthy();
    expect(move).not.toHaveBeenCalled();
    await user.click(within(dialog).getByRole("button", { name: "Move mods" }));
    await waitFor(() => expect(move).toHaveBeenCalledWith(path));
    expect(await screen.findByText("Moved 5 mods")).toBeTruthy();
    expect(screen.getByText("You can manage them on the Mods tab now")).toBeTruthy();
    act(() => usePreferences.setState({ page: "mods" }));
    expect(await screen.findByText("5 mods installed")).toBeTruthy();
    expect(screen.queryByText(/inside the app don't load/)).toBeNull();
  });
  it("asks on the mods page instead of a toast, in the empty list or beside the count", async () => {
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" }));
    mount(createMockApi({ appMods: "mixed" }));
    const user = userEvent.setup();
    expect(await screen.findByText("3 mods inside the app don't load")).toBeTruthy();
    expect(screen.queryByRole("status", { name: "Mods inside the app" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Move" }));
    const dialog = await screen.findByRole("dialog", { name: "Move 3 mods to the game folder" });
    expect(within(dialog).getAllByText("Moves")).toHaveLength(2);
    expect(within(dialog).getByText("Already there")).toBeTruthy();
    expect(
      within(dialog).getByText(
        "A mod that is already in the game folder keeps that copy, and the one inside the app is kept in AMM's backup folder.",
      ),
    ).toBeTruthy();
    await user.click(within(dialog).getByRole("button", { name: "Move mods" }));
    expect(await screen.findByText("Moved 2 mods")).toBeTruthy();
    expect(screen.getByText("Backed up 1 duplicate")).toBeTruthy();
    expect(await screen.findByText("5 mods installed")).toBeTruthy();
  });
  it("offers the move from the empty mods list", async () => {
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" }));
    mount(createMockApi({ appMods: "empty" }));
    const user = userEvent.setup();
    expect(await screen.findByRole("heading", { name: "5 mods are inside the app" })).toBeTruthy();
    expect(screen.queryByText("No mods installed")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Move to the game folder" }));
    expect(
      await screen.findByRole("dialog", { name: "Move 5 mods to the game folder" }),
    ).toBeTruthy();
  });
  it("waits for the UMM update toast before offering to move the mods", async () => {
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "logs" }));
    mount(createMockApi({ outdatedUmm: true, appMods: "empty" }));
    const user = userEvent.setup();
    const update = await screen.findByRole("status", { name: "UMM update" });
    expect(screen.queryByRole("status", { name: "Mods inside the app" })).toBeNull();
    await user.click(within(update).getByRole("button", { name: "Later" }));
    expect(await screen.findByRole("status", { name: "Mods inside the app" })).toBeTruthy();
  });
  it("explains a move macOS blocked and says how many mods are still inside the app", async () => {
    const api = createMockApi({ appMods: "empty", moveFailure: "app_management" });
    const link = vi.spyOn(api.desktop, "openSystemLink");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "logs" }));
    mount(api);
    const user = userEvent.setup();
    const toast = await screen.findByRole("status", { name: "Mods inside the app" });
    await user.click(within(toast).getByRole("button", { name: "Move" }));
    const confirm = await screen.findByRole("dialog", { name: "Move 5 mods to the game folder" });
    await user.click(within(confirm).getByRole("button", { name: "Move mods" }));
    const failed = await screen.findByRole("alert", { name: "Mods inside the app" });
    expect(within(failed).getByText("Not all mods could be moved")).toBeTruthy();
    expect(await within(failed).findByText("4 are still inside the app")).toBeTruthy();
    await user.click(within(failed).getByRole("button", { name: "How to fix it" }));
    const guide = await screen.findByRole("dialog", { name: "macOS blocked changes to ADOFAI" });
    expect(
      within(guide).getByText(
        "Select Quit & Reopen, and once AMM opens again, select Move mods again.",
      ),
    ).toBeTruthy();
    expect(
      within(guide).getByText(
        "The mods that moved are in the game folder. The rest are still inside the app.",
      ),
    ).toBeTruthy();
    await user.click(within(guide).getByRole("button", { name: "Error details" }));
    expect(within(guide).getByText("Move the mods inside the app")).toBeTruthy();
    await user.click(within(guide).getByRole("button", { name: /Open System Settings/ }));
    expect(link).toHaveBeenCalledWith("app_management");
  });
  it("quits Steam before writing the launch option on macOS and starts it again", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi({ outdatedUmm: true, launch: { mode: "steam", delayMs: 0 } });
    const execute = vi.spyOn(api.installation, "execute");
    const links = vi.spyOn(api.desktop, "openSystemLink");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" }));
    mount(api);
    const user = userEvent.setup();
    const toast = await screen.findByRole("status", { name: "UMM update" });
    await user.click(within(toast).getByRole("button", { name: "Update" }));
    const dialog = await screen.findByRole("dialog", {
      name: "AMM needs to quit Steam for a moment",
    });
    expect(within(dialog).getByText('"/Preview/run.sh" %command%')).toBeTruthy();
    expect(execute).not.toHaveBeenCalled();
    await user.click(within(dialog).getByRole("button", { name: "Quit Steam and update" }));
    await waitFor(() =>
      expect(execute).toHaveBeenCalledWith(path, "update", {
        elevated: false,
        launchOption: { accountId: null },
      }),
    );
    expect(links).toHaveBeenCalledWith("steam_exit", "/Preview/ADanceOfFireAndIce.app");
    await waitFor(() =>
      expect(links).toHaveBeenCalledWith("steam_open", "/Preview/ADanceOfFireAndIce.app"),
    );
    expect(await screen.findByText("Launch the game through Steam")).toBeTruthy();
  });
  it("uses the picked Steam account when refreshing an auto-detected game", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi({
      outdatedUmm: true,
      launch: { mode: "steam", accounts: 2, delayMs: 0 },
    });
    const execute = vi.spyOn(api.installation, "execute");
    const loadStatus = api.installation.load;
    const load = vi.spyOn(api.installation, "load");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" }));
    mount(api);
    const user = userEvent.setup();
    const toast = await screen.findByRole("status", { name: "UMM update" });
    await user.click(within(toast).getByRole("button", { name: "Update" }));
    const picker = await screen.findByRole("dialog", {
      name: "Which Steam account should get it?",
    });
    await user.click(within(picker).getByRole("radio", { name: /Planet 2/ }));
    await user.click(within(picker).getByRole("button", { name: "Use this account" }));
    const quit = await screen.findByRole("dialog", {
      name: "AMM needs to quit Steam for a moment",
    });
    await user.click(within(quit).getByRole("button", { name: "Quit Steam and update" }));
    await waitFor(() =>
      expect(execute).toHaveBeenCalledWith(path, "update", {
        elevated: false,
        launchOption: { accountId: "2" },
        accountId: "2",
      }),
    );
    // Let the run finish so nothing carries over into the next test.
    expect(await screen.findByText("Launch the game through Steam")).toBeTruthy();
    const userPath = usePreferences.getState().gamePath;
    expect(userPath).toBeNull();
    act(() => usePreferences.setState({ page: "install" }));
    load.mockClear();
    await user.click(screen.getByRole("button", { name: "Refresh" }));
    await waitFor(() => expect(load).toHaveBeenCalledWith(path, "2"));
    expect(await screen.findByText("Added")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "No launch option" })).toBeNull();

    const anotherPath = "/AnotherLibrary/ADanceOfFireAndIce.app";
    load.mockClear().mockImplementationOnce(async (gamePath, accountId) => ({
      ...(await loadStatus(gamePath, accountId)),
      gamePath: anotherPath,
    }));
    await waitFor(() => expect(useOperations.getState().label).toBeNull());
    await user.click(screen.getByRole("button", { name: "Refresh" }));
    expect(await screen.findByText(anotherPath)).toBeTruthy();
    expect(load.mock.calls).toEqual([[null, null]]);
  });
  it("offers only the launch option when the old patch was kept on purpose", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi({ outdatedUmm: true, launch: { mode: "steam", delayMs: 0 } });
    // The update ran with Steam open, so UMM is new but the old patch still loads the mods.
    await api.installation.execute(path, "update", { launchOption: false });
    const setOption = vi.spyOn(api.installation, "setLaunchOption");
    const execute = vi.spyOn(api.installation, "execute");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" }));
    mount(api);
    const user = userEvent.setup();
    const toast = await screen.findByRole("status", { name: "UMM update" });
    expect(within(toast).getByText("Steam needs the launch option")).toBeTruthy();
    expect(within(toast).queryByText("A UMM update is available")).toBeNull();
    // The sidebar still launches with mods, through the old patch.
    expect(screen.getByRole("button", { name: "Launch game, Launches via Steam" })).toBeTruthy();
    await user.click(within(toast).getByRole("button", { name: "Add" }));
    const quit = await screen.findByRole("dialog", {
      name: "AMM needs to quit Steam for a moment",
    });
    await user.click(within(quit).getByRole("button", { name: "Quit Steam and add it" }));
    await waitFor(() => expect(setOption).toHaveBeenCalledWith(path, null));
    expect(execute).not.toHaveBeenCalled();
    expect(await screen.findByText("Launch option added")).toBeTruthy();
  });
  it("launches the game through Steam from the sidebar", async () => {
    const api = createMockApi({ outdatedUmm: true, launch: { mode: "windows", delayMs: 0 } });
    const links = vi.spyOn(api.desktop, "openSystemLink");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" }));
    mount(api);
    const user = userEvent.setup();
    const button = await screen.findByRole("button", {
      name: "Launch game, Launches via Steam",
    });
    await user.click(button);
    expect(links).toHaveBeenCalledWith("steam_run", "/Preview/ADanceOfFireAndIce.app");
    expect(
      await screen.findByRole("button", {
        name: /^(Launch game, Starting Steam…|Launch game, Starting the game…|Game running, Open now)$/,
      }),
    ).toBeTruthy();
  });
  it("warns before launching without Steam's launch option and can add it first", async () => {
    const api = createMockApi({ launch: { mode: "steam", delayMs: 0 } });
    // Doorstop is installed, but the person still has to paste the launch option.
    await api.installation.execute("/Preview/ADanceOfFireAndIce.app", "install", {
      launchOption: false,
    });
    const links = vi.spyOn(api.desktop, "openSystemLink");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" }));
    mount(api);
    const user = userEvent.setup();
    expect(await screen.findByText("The Steam launch option is missing")).toBeTruthy();
    // The line above the button says why, and the button keeps its usual words.
    const button = await screen.findByRole("button", {
      name: "Launch game, Launches via Steam",
    });
    const note = document.getElementById(button.getAttribute("aria-describedby") ?? "");
    expect(note?.textContent).toMatch(/add it and launch/);
    // Only the warning shows; pressing it opens the explanation beside the sidebar.
    const warning = screen.getByRole("button", { name: "No launch option" });
    await user.click(warning);
    const popover = await screen.findByRole("dialog", { name: "No launch option" });
    expect(within(popover).getByText(/add it and launch/)).toBeTruthy();
    await user.keyboard("{Escape}");
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "No launch option" })).toBeNull(),
    );
    await user.click(button);
    const dialog = await screen.findByRole("dialog", {
      name: "Without the launch option the game starts without mods",
    });
    await user.click(within(dialog).getByRole("button", { name: "Launch without mods" }));
    await waitFor(() =>
      expect(links).toHaveBeenCalledWith("steam_run", "/Preview/ADanceOfFireAndIce.app"),
    );
  });
  it("leaves an unverified Steam launch option distinct from a missing option", async () => {
    const api = createMockApi({ launch: { mode: "steam", accounts: 2 } });
    await api.installation.execute("/Preview/ADanceOfFireAndIce.app", "install", {
      launchOption: false,
    });
    usePreferences.setState({ welcomeOpen: false, completed: true, page: "install" });
    mount(api);
    const user = userEvent.setup();
    await screen.findByRole("heading", { name: "Couldn’t verify the Steam launch option." });
    expect(screen.queryByRole("button", { name: "No launch option" })).toBeNull();
    const choose = screen.getAllByRole("button", { name: "Choose Steam account" });
    await user.click(choose[0]);
    await screen.findByRole("dialog", { name: "Which Steam account should get it?" });
  });
  it("asks before launching while the launch option is unverified", async () => {
    const api = createMockApi({ launch: { mode: "steam", accounts: 2 } });
    await api.installation.execute("/Preview/ADanceOfFireAndIce.app", "install", {
      launchOption: false,
    });
    const links = vi.spyOn(api.desktop, "openSystemLink");
    usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" });
    mount(api);
    const user = userEvent.setup();
    expect(await screen.findByRole("button", { name: "Launch option unverified" })).toBeTruthy();
    await user.click(screen.getByTestId("game-launch"));
    await screen.findByRole("dialog", { name: "AMM couldn't verify the launch option" });
    expect(links).not.toHaveBeenCalledWith("steam_run", expect.anything());
  });
  it("leaves the account to the update while UMM is outdated", async () => {
    const api = createMockApi({ outdatedUmm: true, launch: { mode: "steam", accounts: 2 } });
    usePreferences.setState({ welcomeOpen: false, completed: true, page: "install" });
    mount(api);
    await screen.findByRole("button", { name: "Update UMM" });
    expect(screen.queryByRole("button", { name: "Choose Steam account" })).toBeNull();
  });
  it("keeps Steam open when the selected account already has the launch option", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi({ launch: { mode: "steam", accounts: 2, delayMs: 0 } });
    await api.desktop.openSystemLink("steam_exit");
    await waitFor(async () => expect(await api.installation.isSteamRunning()).toBe(false));
    await api.installation.execute(path, "install", { launchOption: { accountId: "2" } });
    await api.desktop.openSystemLink("steam_open");
    await waitFor(async () => expect(await api.installation.isSteamRunning()).toBe(true));
    const write = vi.spyOn(api.installation, "setLaunchOption");
    const links = vi.spyOn(api.desktop, "openSystemLink");
    usePreferences.setState({ welcomeOpen: false, completed: true, page: "install" });
    mount(api);
    const user = userEvent.setup();
    const choose = await screen.findAllByRole("button", { name: "Choose Steam account" });
    await user.click(choose[0]);
    const picker = await screen.findByRole("dialog", {
      name: "Which Steam account should get it?",
    });
    await user.click(within(picker).getByRole("radio", { name: /Planet 2/ }));
    await user.click(within(picker).getByRole("button", { name: "Use this account" }));
    expect(await screen.findByText("Added")).toBeTruthy();
    expect(useUmmUpdateStore.getState()).toMatchObject({ accountId: "2", accountPath: path });
    expect(write).not.toHaveBeenCalled();
    expect(links).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });
  it.each(["success", "write failure", "link failure"] as const)(
    "adds the launch option and handles %s after quitting Steam",
    async (result) => {
      const path = "/Preview/ADanceOfFireAndIce.app";
      const api = createMockApi({ launch: { mode: "steam", delayMs: 0 } });
      await api.installation.execute(path, "install", { launchOption: false });
      const write = vi.spyOn(api.installation, "setLaunchOption");
      if (result === "write failure") write.mockRejectedValueOnce(new Error("write failed"));
      const open = api.desktop.openSystemLink;
      const links = vi.spyOn(api.desktop, "openSystemLink").mockImplementation(async (target) => {
        if (target === "steam_run") {
          expect((await api.installation.load(path)).launch?.state).toBe("set");
          if (result === "link failure") throw new Error("launch failed");
        }
        return open(target);
      });
      usePreferences.setState({ welcomeOpen: false, completed: true, page: "install" });
      mount(api);
      const user = userEvent.setup();
      await user.click(
        await screen.findByRole("button", { name: "Launch game, Launches via Steam" }),
      );
      await user.click(await screen.findByRole("button", { name: "Add it and launch" }));
      await user.click(await screen.findByRole("button", { name: "Quit Steam and add it" }));
      await waitFor(() => expect(write).toHaveBeenCalledWith(path, null), { timeout: 3_000 });
      await waitFor(() => expect(useOperations.getState().label).toBeNull());
      const opened = links.mock.calls.map(([target]) => target);
      expect(opened).toEqual(
        result === "success"
          ? ["steam_exit", "steam_run"]
          : result === "write failure"
            ? ["steam_exit", "steam_open"]
            : ["steam_exit", "steam_run", "steam_open"],
      );
    },
  );
  it("shows manual instructions without launching when another loader owns the option", async () => {
    const api = createMockApi({ launch: { mode: "steam", reason: "steam_option_conflict" } });
    await api.installation.execute("/Preview/ADanceOfFireAndIce.app", "install", {
      launchOption: false,
    });
    const links = vi.spyOn(api.desktop, "openSystemLink");
    usePreferences.setState({ welcomeOpen: false, completed: true, page: "install" });
    mount(api);
    const user = userEvent.setup();
    await user.click(
      await screen.findByRole("button", { name: "Launch game, Launches via Steam" }),
    );
    await user.click(await screen.findByRole("button", { name: "Add it and launch" }));
    expect(await screen.findByText(/already starts another mod loader/)).toBeTruthy();
    expect(links).not.toHaveBeenCalled();
  });
  it("reopens Steam if it quits after canceling the install", async () => {
    const api = createMockApi({ launch: { mode: "steam", delayMs: 0 } });
    let running = true;
    vi.spyOn(api.installation, "isSteamRunning").mockImplementation(async () => running);
    const execute = vi.spyOn(api.installation, "execute");
    const links = vi.spyOn(api.desktop, "openSystemLink").mockImplementation(async (target) => {
      if (target === "steam_open") running = true;
    });
    usePreferences.setState({ onboarding: { step: "installation", readyBack: "experience" } });
    mount(api);
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Install UMM" }));
    await user.click(await screen.findByRole("button", { name: "Quit Steam and install" }));
    await user.click(await screen.findByRole("button", { name: "Cancel" }));
    running = false;
    await waitFor(
      () =>
        expect(links.mock.calls).toEqual([
          ["steam_exit", "/Preview/ADanceOfFireAndIce.app"],
          ["steam_open", "/Preview/ADanceOfFireAndIce.app"],
        ]),
      {
        timeout: 3_000,
      },
    );
    expect(execute).not.toHaveBeenCalled();
    await waitFor(() => expect(useOperations.getState().label).toBeNull());
  });
  it("keeps the update off while ADOFAI runs and turns it on once the game quits", async () => {
    const api = createMockApi({ outdatedUmm: true });
    let running = true;
    vi.spyOn(api.installation, "isGameRunning").mockImplementation(async () => running);
    const execute = vi.spyOn(api.installation, "execute");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "install" }));
    mount(api);
    const update = () => screen.getByRole<HTMLButtonElement>("button", { name: "Update UMM" });
    expect(await screen.findByText("Running · Close it before installing")).toBeTruthy();
    expect(update().disabled).toBe(true);
    act(() => usePreferences.setState({ page: "mods" }));
    const toast = await screen.findByRole("status", { name: "UMM update" });
    expect(within(toast).getByText("Close ADOFAI to update")).toBeTruthy();
    expect(within(toast).getByRole<HTMLButtonElement>("button", { name: "Update" }).disabled).toBe(
      true,
    );
    running = false;
    await waitFor(
      () =>
        expect(
          within(toast).getByRole<HTMLButtonElement>("button", { name: "Update" }).disabled,
        ).toBe(false),
      { timeout: 4000 },
    );
    expect(within(toast).queryByText("Close ADOFAI to update")).toBeNull();
    act(() => usePreferences.setState({ page: "install" }));
    expect(update().disabled).toBe(false);
    expect(execute).not.toHaveBeenCalled();
  }, 15000);
  it("asks to close ADOFAI when the update finds it running, without retrying on its own", async () => {
    // The running check has not seen the game yet, so only the engine notices it.
    const api = createMockApi({ outdatedUmm: true, ummFailure: "game_running" });
    const execute = vi.spyOn(api.installation, "execute");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" }));
    mount(api);
    const user = userEvent.setup();
    const toast = await screen.findByRole("status", { name: "UMM update" });
    const update = () => within(toast).getByRole<HTMLButtonElement>("button", { name: "Update" });
    await user.click(update());
    expect(await within(toast).findByText("Close ADOFAI to update")).toBeTruthy();
    expect(update().disabled).toBe(true);
    expect(screen.queryByRole("alert")).toBeNull();
    await waitFor(() => expect(update().disabled).toBe(false), { timeout: 4000 });
    expect(execute).toHaveBeenCalledTimes(1);
    await user.click(update());
    expect(await screen.findByText("UMM is up to date")).toBeTruthy();
    expect(execute).toHaveBeenCalledTimes(2);
  }, 15000);
  it("follows ADOFAI starting and quitting without a refresh", async () => {
    const api = createMockApi();
    let running = false;
    vi.spyOn(api.installation, "isGameRunning").mockImplementation(async () => running);
    const load = vi.spyOn(api.installation, "load");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "install" }));
    mount(api);
    const install = () => screen.getByRole<HTMLButtonElement>("button", { name: "Install UMM" });
    await waitFor(() => expect(install().disabled).toBe(false));
    running = true;
    expect(
      await screen.findByText("Running · Close it before installing", {}, { timeout: 4000 }),
    ).toBeTruthy();
    expect(install().disabled).toBe(true);
    const loads = load.mock.calls.length;
    running = false;
    await waitFor(
      () => expect(screen.queryByText("Running · Close it before installing")).toBeNull(),
      {
        timeout: 4000,
      },
    );
    expect(install().disabled).toBe(false);
    // Mods switched on or off in the game are saved when it quits, so the status is read again.
    await waitFor(() => expect(load.mock.calls.length).toBeGreaterThan(loads));
  }, 15000);
  it("explains a failed update with steps, its state and the error details", async () => {
    const api = createMockApi({ outdatedUmm: true, ummFailure: "access_denied" });
    const reveal = vi.spyOn(api.desktop, "reveal");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "mods" }));
    mount(api);
    const user = userEvent.setup();
    const toast = await screen.findByRole("status", { name: "UMM update" });
    await user.click(within(toast).getByRole("button", { name: "Update" }));
    const failed = await screen.findByRole("alert", { name: "UMM update" });
    expect(within(failed).getByText("UMM couldn't be updated")).toBeTruthy();
    expect(within(failed).getByText("AMM needs permission for the game folder")).toBeTruthy();
    await user.click(within(failed).getByRole("button", { name: "How to fix it" }));
    const dialog = await screen.findByRole("dialog", { name: "The game folder can't be changed" });
    expect(
      within(dialog).getByText(
        "The account you are signed in with can't change files in the game folder.",
      ),
    ).toBeTruthy();
    expect(within(dialog).getAllByRole("listitem")).toHaveLength(2);
    expect(
      within(dialog).getByText(
        "Your mods and settings are unchanged, and UMM is as it was before the update.",
      ),
    ).toBeTruthy();
    expect(within(dialog).queryByText(/0Harmony\.dll/)).toBeNull();
    await user.click(within(dialog).getByRole("button", { name: "Error details" }));
    expect(
      within(dialog).getByText(
        "/Preview/ADanceOfFireAndIce.app/Contents/Resources/Data/Managed/UnityModManager/0Harmony.dll",
      ),
    ).toBeTruthy();
    expect(within(dialog).getByText("UMM update 0.32.5 → 0.34.2")).toBeTruthy();
    expect(within(dialog).getByText(/^AMM 0\.2\.1 · macOS aarch64 · /)).toBeTruthy();
    await user.click(within(dialog).getByRole("button", { name: "Open game folder" }));
    expect(reveal).toHaveBeenCalledWith("/Preview");
    await user.click(within(dialog).getByRole("button", { name: "Try again" }));
    expect(await screen.findByText("UMM is up to date")).toBeTruthy();
    expect(screen.queryByRole("dialog", { name: "The game folder can't be changed" })).toBeNull();
  });
  it("opens the guide right away when the install page update fails", async () => {
    const api = createMockApi({ outdatedUmm: true, ummFailure: "app_management" });
    const link = vi.spyOn(api.desktop, "openSystemLink");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "install" }));
    mount(api);
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Update UMM" }));
    const dialog = await screen.findByRole("dialog", { name: "macOS blocked changes to ADOFAI" });
    expect(within(dialog).getByText("UMM couldn't be updated")).toBeTruthy();
    expect(within(dialog).queryByRole("button", { name: "Try again" })).toBeNull();
    await user.click(within(dialog).getByRole("button", { name: "Open System Settings" }));
    expect(link).toHaveBeenCalledWith("app_management");
    // The footer button; the dialog corner has an icon button with the same name but no text.
    await user.click(within(dialog).getByText("Close", { selector: "button" }));
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "macOS blocked changes to ADOFAI" })).toBeNull(),
    );
    expect(screen.getByRole("button", { name: "Update UMM" })).toBeTruthy();
    expect(screen.queryByRole("alert", { name: "UMM update" })).toBeNull();
  });
  it("guides a failed Windows install and retries it as administrator", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi({ platform: "windows", ummFailure: "access_denied" });
    const execute = vi.spyOn(api.installation, "execute");
    act(() => usePreferences.setState({ welcomeOpen: false, completed: true, page: "install" }));
    mount(api);
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Install UMM" }));
    const dialog = await screen.findByRole("dialog", { name: "The game folder can't be changed" });
    expect(within(dialog).getByText("UMM couldn't be installed")).toBeTruthy();
    expect(
      within(dialog).getByText(
        "If it still fails, select Install as administrator and choose Yes when Windows asks.",
      ),
    ).toBeTruthy();
    expect(
      within(dialog).getByText(
        "Your mods and settings are unchanged, and the game files are as they were before the install.",
      ),
    ).toBeTruthy();
    await user.click(within(dialog).getByRole("button", { name: "Install as administrator" }));
    await waitFor(() =>
      expect(execute).toHaveBeenLastCalledWith(path, "install", { elevated: true }),
    );
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "The game folder can't be changed" })).toBeNull(),
    );
    expect(await screen.findByRole("heading", { name: "UMM is installed." })).toBeTruthy();
  });
  it("tells a returning player with an old UMM to update before getting started", async () => {
    const api = createMockApi({ outdatedUmm: true });
    mount(api);
    const user = userEvent.setup();
    await user.click(await screen.findByTestId("experience-returning"));
    expect(
      await screen.findByText(
        "A newer UMM is available. Update it to use recent mods. Your mods and settings stay as they are.",
      ),
    ).toBeTruthy();
    expect(screen.getByTestId("get-started")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Update UMM" }));
    expect(await screen.findByText("Select Get Started to open the mod manager.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Update UMM" })).toBeNull();
  });
  it("offers the UMM update on the welcome installation step instead of the toast", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi({ outdatedUmm: true });
    const execute = vi.spyOn(api.installation, "execute");
    act(() =>
      usePreferences.setState({ onboarding: { step: "installation", readyBack: "installation" } }),
    );
    mount(api);
    const user = userEvent.setup();
    const update = await screen.findByRole("button", { name: "Update UMM" });
    expect(screen.getByRole("button", { name: "Continue" })).toBeTruthy();
    expect(screen.queryByRole("status", { name: "UMM update" })).toBeNull();
    await user.click(update);
    await waitFor(() => expect(execute).toHaveBeenCalledWith(path, "update", { elevated: false }));
    await screen.findByText("Installed");
    expect(screen.queryByRole("button", { name: "Update UMM" })).toBeNull();
  });
  it("installs UMM from welcome on macOS by quitting Steam and writing the launch option", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi({ launch: { mode: "steam", delayMs: 0 } });
    const execute = vi.spyOn(api.installation, "execute");
    const links = vi.spyOn(api.desktop, "openSystemLink");
    act(() =>
      usePreferences.setState({ onboarding: { step: "installation", readyBack: "installation" } }),
    );
    mount(api);
    const user = userEvent.setup();
    expect(
      await screen.findByText(
        "Unity Mod Manager is required to load mods. UMM starts along with ADOFAI when Steam launches it.",
      ),
    ).toBeTruthy();
    await user.click(await screen.findByRole("button", { name: "Install UMM" }));
    const quit = await screen.findByRole("dialog", {
      name: "AMM needs to quit Steam for a moment",
    });
    expect(execute).not.toHaveBeenCalled();
    await user.click(within(quit).getByRole("button", { name: "Quit Steam and install" }));
    await waitFor(() =>
      expect(execute).toHaveBeenCalledWith(path, "install", {
        elevated: false,
        launchOption: { accountId: null },
      }),
    );
    await waitFor(() =>
      expect(links).toHaveBeenCalledWith("steam_open", "/Preview/ADanceOfFireAndIce.app"),
    );
    expect(await screen.findByText(/From now on, launch ADOFAI through Steam\./)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(usePreferences.getState().onboarding.step).toBe("modSettings");
  });
  it("goes on from welcome once the person has seen how to paste the launch option", async () => {
    const api = createMockApi({
      launch: { mode: "steam", reason: "steam_config_unreadable", delayMs: 0 },
    });
    act(() =>
      usePreferences.setState({ onboarding: { step: "installation", readyBack: "installation" } }),
    );
    mount(api);
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Install UMM" }));
    const manual = await screen.findByRole("dialog", {
      name: "Add the Steam launch option yourself",
    });
    expect(within(manual).getByText('"/Preview/run.sh" %command%')).toBeTruthy();
    await user.click(within(manual).getByRole("button", { name: "Continue" }));
    expect(usePreferences.getState().onboarding.step).toBe("modSettings");
  });
  it("keeps welcome on the install step while the launch option is missing", async () => {
    const api = createMockApi({ launch: { mode: "steam", delayMs: 0 } });
    // Doorstop is in, but Steam was open, so the launch option still has to be added.
    await api.installation.execute("/Preview/ADanceOfFireAndIce.app", "install", {
      launchOption: false,
    });
    act(() =>
      usePreferences.setState({ onboarding: { step: "installation", readyBack: "installation" } }),
    );
    mount(api);
    expect(
      await screen.findByText("Until the launch option is in, ADOFAI starts without mods."),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "Add launch option" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Continue" })).toBeNull();
  });
  it("shows update lookup failures and allows retry", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi();
    await api.mods.install(path, { path: "/Preview/mod.zip" });
    const list = api.catalog.list;
    const lookup = vi.spyOn(api.catalog, "list").mockRejectedValue(new Error("offline"));
    act(() =>
      usePreferences.setState({
        welcomeOpen: false,
        completed: true,
        page: "mods",
        gamePath: path,
      }),
    );
    mount(api);
    const user = userEvent.setup();
    const check = await screen.findByRole("button", { name: "Check for updates" });
    await waitFor(() => expect(check.hasAttribute("disabled")).toBe(false));
    await user.click(check);
    await screen.findByText("Unable to check for updates. Please try again.");
    lookup.mockImplementation(list);
    await user.click(check);
    await screen.findByText("Updates available: 0");
  });
  it("rejects an update archive for another mod and releases the download", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi();
    await api.mods.install(path, { path: "/Preview/mod.zip" });
    const list = api.catalog.list;
    vi.spyOn(api.catalog, "list").mockImplementation(async () =>
      (await list()).map((mod) => (mod.id === "jrp" ? { ...mod, version: "2.0" } : mod)),
    );
    vi.spyOn(api.mods, "inspect").mockResolvedValue({
      id: "WrongMod",
      name: "Wrong",
      version: "2.0",
      alreadyInstalled: false,
    });
    const discard = vi.spyOn(api.catalog, "discard");
    const install = vi.spyOn(api.mods, "install");
    act(() =>
      usePreferences.setState({
        welcomeOpen: false,
        completed: true,
        page: "mods",
        gamePath: path,
      }),
    );
    mount(api);
    const user = userEvent.setup();
    const check = await screen.findByRole("button", { name: "Check for updates" });
    await waitFor(() => expect(check.hasAttribute("disabled")).toBe(false));
    await user.click(check);
    await user.click(await screen.findByRole("button", { name: "Update JipperResourcePack" }));
    await waitFor(() => expect(useOperations.getState().error).toBe("mods.update.archiveMismatch"));
    expect(screen.queryByRole("dialog", { name: "Confirm mod installation" })).toBeNull();
    expect(discard).toHaveBeenCalledTimes(1);
    expect(install).not.toHaveBeenCalled();
  });
  it("opens settings directly and reopens welcome from the settings dialog", async () => {
    mount();
    const user = userEvent.setup();
    await user.click(screen.getByTestId("experience-returning"));
    await user.click(await screen.findByTestId("get-started"));
    await screen.findByTestId("app-settings");
    expect(usePreferences.getState().completed).toBe(true);
    await user.click(screen.getByTestId("app-settings"));
    await screen.findByRole("dialog", { name: "App settings" });
    const language = screen.getByRole("combobox", { name: "Language" });
    expect(document.activeElement).toBe(screen.getByRole("heading", { name: "App settings" }));
    expect(document.activeElement).not.toBe(language);
    expect(screen.queryByRole("menu")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Back to welcome" }));
    await screen.findByRole("heading", { name: "ADOFAI Mod Manager" });
    expect(usePreferences.getState().completed).toBe(true);
    expect(document.querySelectorAll(".orbital-artwork img")).toHaveLength(0);
  });
  it("turns automatic updates off and on from settings", async () => {
    mount();
    const user = userEvent.setup();
    await user.keyboard("{Control>},{/Control}");
    await screen.findByRole("dialog", { name: "App settings" });
    const toggle = screen.getByRole("checkbox", { name: /Automatic updates/ }) as HTMLInputElement;
    expect(toggle.checked).toBe(true);
    await user.click(toggle);
    expect(usePreferences.getState().autoUpdate).toBe(false);
    await user.click(screen.getByText("Automatic updates"));
    expect(usePreferences.getState().autoUpdate).toBe(true);
  });
  it("changes settings language through the shadcn select with keyboard navigation", async () => {
    mount();
    const user = userEvent.setup();
    await user.keyboard("{Control>},{/Control}");
    await screen.findByRole("dialog", { name: "App settings" });
    const language = screen.getByRole("combobox", { name: "Language" });
    expect(language.getAttribute("data-slot")).toBe("select-trigger");
    await user.tab();
    expect(document.activeElement).toBe(language);
    await user.keyboard(" ");
    await screen.findByRole("listbox");
    expect(screen.getAllByRole("option")).toHaveLength(5);
    await user.keyboard("{Home}{ArrowDown}{Enter}");
    await waitFor(() => expect(usePreferences.getState().language).toBe("ko"));
    expect(language.textContent).toContain("한국어");
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(screen.getByRole("dialog")).toBeTruthy();
    await user.keyboard(" ");
    await screen.findByRole("listbox");
    await user.keyboard("{Home}{ArrowDown}{ArrowDown}{ArrowDown}{Enter}");
    await waitFor(() => expect(usePreferences.getState().language).toBe("es"));
    expect(language.textContent).toContain("Español (Latinoamérica)");
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(screen.getByRole("dialog")).toBeTruthy();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });
  it("installs the new recommendations independently, configures only onboarding installs, and finishes", async () => {
    const api = mount();
    const setup = vi.spyOn(api.mods, "configureOnboarding");
    const user = userEvent.setup();
    await user.click(screen.getByTestId("experience-new"));
    await screen.findByRole("heading", { name: "Switch ADOFAI to alpha?" });
    expect(screen.getByText("OPTIONAL · BEFORE INSTALLING UMM")).toBeTruthy();
    expect(screen.getAllByRole("img")).toHaveLength(1);
    screen.getByRole("img", {
      name: "Steam Library context menu for A Dance of Fire and Ice with Properties highlighted.",
    });
    const steps = within(screen.getByRole("region", { name: "How to switch to alpha in Steam" }))
      .getAllByRole("listitem")
      .map((item) => item.querySelector("strong")?.textContent);
    expect(steps).toEqual([
      "Open Properties",
      "Open Game Versions & Betas",
      "Enter the code",
      "Select alpha",
      "Start the update",
    ]);
    const code = screen.getByRole("button", { name: /Enter the code/ });
    await user.click(code);
    expect(code.getAttribute("aria-current")).toBe("step");
    expect(screen.getByText("thisisnotrhythmdoctor")).toBeTruthy();
    screen.getByRole("img", { name: /Private Versions code field and Check Code button/ });
    await user.click(screen.getByRole("button", { name: /Select alpha/ }));
    screen.getByRole("img", {
      name: "Steam Game Versions & Betas list with alpha (Public alpha) highlighted.",
    });
    await user.click(screen.getByRole("button", { name: /Start the update/ }));
    screen.getByRole("img", {
      name: "Steam Library page for A Dance of Fire and Ice with the UPDATE button highlighted.",
    });
    expect(screen.getByText("Waiting for alpha update…")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Continue to UMM installation" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Continue without alpha" }));
    const installUmm = await screen.findByRole("button", { name: "Install UMM" });
    await waitFor(() => expect(installUmm.hasAttribute("disabled")).toBe(false));
    await user.click(installUmm);
    await user.click(await screen.findByRole("button", { name: "Continue" }));
    await screen.findByRole("heading", { name: "You can now open the mod menu" });
    expect(document.querySelector(".mod-settings-guide video")).not.toBeNull();
    const shortcutVideo = document.querySelector<HTMLVideoElement>(".mod-settings-guide video");
    if (!shortcutVideo) throw new Error("Missing mod settings video");
    const keys = document.querySelectorAll(".shortcut-preview kbd");
    for (const [frame, ctrl, f10] of [
      [159, false, false],
      [160, true, false],
      [176, true, false],
      [177, true, true],
      [200, true, true],
      [201, false, false],
      [144, false, false],
    ] as const) {
      shortcutVideo.currentTime = frame / 60;
      fireEvent.seeked(shortcutVideo);
      expect(keys[0]?.getAttribute("data-pressed")).toBe(String(ctrl));
      expect(keys[1]?.getAttribute("data-pressed")).toBe(String(f10));
    }
    const changeShortcut = await screen.findByRole("button", {
      name: "Change shortcut: Ctrl + F10",
    });
    await waitFor(() => expect(changeShortcut.hasAttribute("disabled")).toBe(false));
    await user.click(changeShortcut);
    fireEvent.keyDown(window, { code: "Escape" });
    expect(changeShortcut.getAttribute("aria-pressed")).toBe("false");
    await user.click(changeShortcut);
    fireEvent.keyDown(window, { code: "KeyK", ctrlKey: true, shiftKey: true });
    await screen.findByRole("button", { name: "Change shortcut: Ctrl + Shift + K" });
    expect(
      screen.getByText("Launch A Dance of Fire and Ice, then press Ctrl + Shift + K."),
    ).toBeTruthy();
    expect(await api.mods.loadUmmShortcut("/Preview/ADanceOfFireAndIce.app")).toEqual({
      keyCode: "K",
      modifiers: 3,
    });
    shortcutVideo.currentTime = 177 / 60;
    fireEvent.seeked(shortcutVideo);
    expect(
      [...document.querySelectorAll(".shortcut-preview kbd")].every(
        (key) => key.getAttribute("data-pressed") === "true",
      ),
    ).toBe(true);
    await user.click(screen.getByRole("button", { name: "Got it" }));
    await screen.findByRole("heading", { name: "How should we install your mods?" });
    const jrpRoute = screen.getByTestId("route-jrp");
    await waitFor(() => expect(jrpRoute.hasAttribute("disabled")).toBe(false));
    expect(jrpRoute.getAttribute("aria-labelledby")).toBe("route-jrp-title");
    await user.click(jrpRoute);
    // The route page only leads on; each JRP page installs or skips its own mod.
    await screen.findByRole("heading", { name: "JipperResourcePack" });
    expect(setup).not.toHaveBeenCalled();
    await user.click(screen.getByTestId("install-jrp"));
    await waitFor(() => expect(screen.getByTestId("install-jrp").textContent).toBe("Installed"));
    expect(setup).toHaveBeenCalledWith("/Preview/ADanceOfFireAndIce.app", "jrp-defaults");
    await user.click(screen.getByRole("button", { name: "Continue" }));
    await screen.findByRole("heading", { name: "Key bindings" });
    await user.click(await screen.findByRole("button", { name: "Save & continue" }));
    await screen.findByRole("heading", { name: "Keyboard Chatter Blocker" });
    await user.click(screen.getByTestId("install-chatter"));
    await waitFor(() =>
      expect(setup).toHaveBeenCalledWith("/Preview/ADanceOfFireAndIce.app", "chatter-defaults"),
    );
    await user.click(await screen.findByRole("button", { name: "Continue" }));
    await screen.findByRole("heading", { name: "Enhanced Effect Remover" });
    screen.getByRole("slider", { name: "Drag the line to compare before and after" });
    expect(screen.getByTestId("install-effects").textContent).toBe("Install");
    await user.click(screen.getByRole("button", { name: "Skip" }));
    await waitFor(() => expect(usePreferences.getState().onboarding.step).toBe("tufIntro"));
    const skipTufIntro = await screen.findByRole("button", { name: "Skip" });
    expect(skipTufIntro.closest(".onboarding-footer")).not.toBeNull();
    await user.click(skipTufIntro);
    await user.click(await screen.findByTestId("install-tufLite"));
    await waitFor(() =>
      expect(screen.getByTestId("install-tufLite").textContent).toBe("Installed"),
    );
    await user.click(screen.getByTestId("install-tuf"));
    await waitFor(() =>
      expect(setup).toHaveBeenCalledWith("/Preview/ADanceOfFireAndIce.app", "tuf-overlay"),
    );
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Continue" }).hasAttribute("disabled")).toBe(false),
    );
    await user.click(screen.getByRole("button", { name: "Continue" }));
    await screen.findByRole("heading", { name: "More mods" });
    expect(screen.queryByRole("heading", { name: "PACL2" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Enhanced Effect Remover" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Skip" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Recommended settings" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Continue" }));
    await user.click(await screen.findByTestId("get-started"));
    await screen.findByTestId("nav-mods");
    expect(usePreferences.getState().page).toBe("mods");
  });
  it("installs Element alone on the all-in-one route and leaves the effect remover out", async () => {
    const path = "/Preview/ADanceOfFireAndIce.app";
    const api = createMockApi();
    await api.installation.execute(path, "install");
    act(() =>
      usePreferences.setState({
        gamePath: path,
        onboarding: { step: "route", readyBack: "modSettings" },
      }),
    );
    mount(api);
    const user = userEvent.setup();
    const allInOne = await screen.findByTestId("route-element");
    await waitFor(() => expect(allInOne.hasAttribute("disabled")).toBe(false));
    const allInOneCard = within(screen.getByRole("region", { name: /All-in-one/ }));
    expect(allInOneCard.getByText("Recommended")).toBeTruthy();
    expect(
      within(screen.getByRole("region", { name: "Built on JipperResourcePack" })).getByText(
        /Enhanced Effect Remover/,
      ),
    ).toBeTruthy();
    expect(allInOne.textContent).toBe("Explore Element");
    const seed = vi.spyOn(api.elementNote, "saveKeys");
    await user.click(allInOne);
    await screen.findByRole("heading", { name: "Element" });
    expect(usePreferences.getState().onboarding.route).toBe("element");
    // The route page only leads on; the introduction installs Element.
    expect(
      (await api.installation.load(path)).mods.some((mod) => mod.id === "Element" && mod.installed),
    ).toBe(false);
    expect(seed).not.toHaveBeenCalled();
    const topics = within(screen.getByRole("group", { name: "Choose a feature" }));
    expect(topics.getAllByRole("button")).toHaveLength(5);
    expect(document.querySelector("#element-topic-preview video")).not.toBeNull();
    await user.click(topics.getByRole("button", { name: /See the tiles clearly/ }));
    screen.getByRole("slider", { name: "Drag the line to compare before and after" });
    await user.click(topics.getByRole("button", { name: /Open settings/ }));
    expect(document.querySelector("#element-topic-preview video")).not.toBeNull();
    expect(screen.getByText("Left Ctrl")).toBeTruthy();
    const install = screen.getByTestId("element-continue");
    await waitFor(() => expect(install.hasAttribute("disabled")).toBe(false));
    expect(install.textContent).toBe("Install and continue");
    await user.click(install);
    // ElementNote's keys, set the way JRP's are, on its own first-install layouts.
    await screen.findByRole("heading", { name: "Key bindings" });
    // ElementNote hasn't run yet, so it will start on 10K hands and no foot keys.
    expect(seed).toHaveBeenCalledWith(
      "hand-10k",
      ["TAB", "1", "2", "E", "P", "EQUALS", "BACKSPACE", "BACKSLASH", "SPACE", "21"],
      "foot-0k",
    );
    expect(screen.getByText("ElementNote")).toBeTruthy();
    const layout = within(screen.getByRole("group", { name: "10K key bindings" }));
    expect(layout.getAllByRole("button")).toHaveLength(10);
    const thumb = layout.getByRole("button", { name: /^left thumb, current key Space$/ });
    await user.click(thumb);
    fireEvent.keyDown(window, { code: "KeyV" });
    await waitFor(() => expect(thumb.textContent).toBe("V"));
    await user.click(screen.getByRole("radio", { name: "16K" }));
    expect(screen.getByRole("group", { name: "16K key bindings" })).toBeTruthy();
    await user.click(screen.getByRole("radio", { name: "10K" }));
    seed.mockClear();
    await user.click(screen.getByRole("button", { name: "Save & continue" }));
    await waitFor(() => expect(usePreferences.getState().onboarding.step).toBe("tufIntro"));
    // The foot tab waiting from the install stays; only the hand keys change.
    expect(seed).toHaveBeenCalledWith("hand-10k", [
      "TAB",
      "1",
      "2",
      "E",
      "P",
      "EQUALS",
      "BACKSPACE",
      "BACKSLASH",
      "V",
      "21",
    ]);
    expect(await api.elementNote.loadKeys()).toMatchObject({ tab: "hand-10k" });
    await user.click(screen.getByRole("button", { name: "Back" }));
    await screen.findByRole("heading", { name: "Key bindings" });
    // The saved key comes back when the page opens again.
    expect(
      within(screen.getByRole("group", { name: "10K key bindings" })).getByRole("button", {
        name: /^left thumb, current key V$/,
      }),
    ).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Back" }));
    await screen.findByRole("heading", { name: "Element" });
    // Installed already, so the introduction now continues instead of installing again.
    expect(screen.getByTestId("element-continue").textContent).toBe("Continue");
    await user.click(screen.getByRole("button", { name: "Back" }));
    await screen.findByTestId("route-element");
    await user.click(screen.getByRole("button", { name: "Skip" }));
    await waitFor(() => expect(usePreferences.getState().onboarding.step).toBe("tufIntro"));
    act(() =>
      usePreferences.setState({ onboarding: { step: "more", readyBack: "tuf", route: "element" } }),
    );
    await screen.findByRole("heading", { name: "More mods" });
    expect(screen.queryByRole("heading", { name: "Enhanced Effect Remover" })).toBeNull();
  });
  it("offers to continue without alpha until a completed alpha update is detected", async () => {
    const api = createMockApi();
    const load = api.installation.load;
    const reload = vi.spyOn(api.installation, "load");
    mount(api);
    const user = userEvent.setup();
    await user.click(screen.getByTestId("experience-new"));
    await screen.findByRole("heading", { name: "Switch ADOFAI to alpha?" });
    expect(screen.getByText("Waiting for alpha update…")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Continue to UMM installation" })).toBeNull();
    expect(
      screen.getByRole("button", { name: "Continue without alpha" }).hasAttribute("disabled"),
    ).toBe(false);
    expect(screen.queryByRole("button", { name: "Check again" })).toBeNull();
    expect(screen.queryByText(/Wait for Steam to finish updating/)).toBeNull();
    reload.mockImplementation(async (path) => ({
      ...(await load(path)),
      steamBranch: "alpha",
      alphaInstalled: false,
    }));
    const calls = reload.mock.calls.length;
    act(() => window.dispatchEvent(new Event("focus")));
    await waitFor(() => expect(reload.mock.calls.length).toBeGreaterThan(calls));
    expect(screen.getByText("Waiting for alpha update…")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Continue to UMM installation" })).toBeNull();
    reload.mockImplementation(async (path) => ({
      ...(await load(path)),
      steamBranch: "alpha",
      alphaInstalled: true,
    }));
    act(() => window.dispatchEvent(new Event("focus")));
    const next = await screen.findByRole("button", { name: "Continue to UMM installation" });
    expect(next.hasAttribute("disabled")).toBe(false);
    expect(screen.getByText("Alpha is installed")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Continue without alpha" })).toBeNull();
    expect(usePreferences.getState().onboarding.step).toBe("alpha");
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("2");
    await user.click(next);
    await screen.findByRole("button", { name: "Install UMM" });
    await user.click(screen.getByRole("button", { name: "Back" }));
    await screen.findByTestId("experience-new");
    await user.click(screen.getByTestId("experience-new"));
    await screen.findByRole("button", { name: "Install UMM" });
    expect(usePreferences.getState().onboarding.step).toBe("installation");
  });
  it("still skips the guide when alpha is already installed before setup begins", async () => {
    const api = createMockApi();
    const load = api.installation.load;
    const reload = vi.spyOn(api.installation, "load");
    reload.mockImplementation(async (path) => ({
      ...(await load(path)),
      steamBranch: "alpha",
      alphaInstalled: true,
    }));
    mount(api);
    const user = userEvent.setup();
    await waitFor(() => expect(reload).toHaveBeenCalled());
    await user.click(screen.getByTestId("experience-new"));
    await screen.findByRole("button", { name: "Install UMM" });
    expect(usePreferences.getState().onboarding.step).toBe("installation");
    expect(screen.queryByRole("heading", { name: "Switch ADOFAI to alpha?" })).toBeNull();
  });
  it("detects a completed alpha update automatically while the guide stays open", async () => {
    const api = createMockApi();
    const load = api.installation.load;
    const reload = vi.spyOn(api.installation, "load");
    mount(api);
    const user = userEvent.setup();
    await user.click(screen.getByTestId("experience-new"));
    await screen.findByRole("heading", { name: "Switch ADOFAI to alpha?" });
    expect(screen.getByText("Waiting for alpha update…")).toBeTruthy();
    reload.mockImplementation(async (path) => ({
      ...(await load(path)),
      steamBranch: "alpha",
      alphaInstalled: true,
    }));
    await waitFor(
      () =>
        expect(
          screen
            .getByRole("button", { name: "Continue to UMM installation" })
            .hasAttribute("disabled"),
        ).toBe(false),
      {
        timeout: 4_000,
      },
    );
    expect(usePreferences.getState().onboarding.step).toBe("alpha");
    await user.click(screen.getByRole("button", { name: "Continue to UMM installation" }));
    await screen.findByRole("button", { name: "Install UMM" });
    const calls = reload.mock.calls.length;
    act(() => window.dispatchEvent(new Event("focus")));
    expect(reload).toHaveBeenCalledTimes(calls);
  });
  it("cancels a ZIP import without installing and retains the inspected game when selection changes", async () => {
    act(() => usePreferences.setState({ welcomeOpen: false, page: "mods", completed: true }));
    const api = mount();
    const install = vi.spyOn(api.mods, "install");
    const user = userEvent.setup();
    const add = await screen.findByRole("button", { name: /Add Mod/ });
    await waitFor(() => expect(add.hasAttribute("disabled")).toBe(false));
    await user.click(add);
    await user.click(await screen.findByRole("button", { name: "Cancel" }));
    expect(install).not.toHaveBeenCalled();
    expect(screen.queryByTestId("install-celebration")).toBeNull();
    await user.click(add);
    await screen.findByRole("dialog", { name: "Confirm mod installation" });
    act(() => usePreferences.getState().setGamePath("/other/game"));
    await user.click(screen.getByRole("button", { name: "Install" }));
    await waitFor(() =>
      expect(install).toHaveBeenCalledWith("/Preview/ADanceOfFireAndIce.app", {
        path: "/Preview/mod.zip",
      }),
    );
  });
});
