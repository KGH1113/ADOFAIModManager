import { render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import i18n from "@/i18n/i18n";
import { type InjectionMethod, mapInstallation } from "@/models/installation/installation-model";
import { engineResponseSchema } from "@/schemas/engine/engine-schema";
import { useUmmUpdateStore } from "@/state/installation/umm-update-store";
import { GameSetupCard } from "./game-setup-card";

const initialUpdate = useUmmUpdateStore.getState();

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  useUmmUpdateStore.setState(initialUpdate, true);
});

function installation(status: {
  injectionMethod: InjectionMethod;
  hookInstalled: boolean;
  managerInstalled: boolean;
}) {
  return mapInstallation(
    engineResponseSchema.parse({
      ok: true,
      detected: true,
      gameRunning: false,
      status: { appPath: "/Games/ADOFAI", managerVersion: "0.33.3.0", ...status },
    }),
  );
}

const card = (status: {
  injectionMethod: InjectionMethod;
  hookInstalled: boolean;
  managerInstalled: boolean;
}) => (
  <GameSetupCard
    installation={installation(status)}
    busy={false}
    loading={false}
    choose={() => {}}
    refresh={() => {}}
  />
);

it("shows a Doorstop deployment as installed without a double-injection warning", () => {
  render(card({ injectionMethod: "doorstop", hookInstalled: false, managerInstalled: true }));
  expect(screen.getByRole("heading", { name: "UMM is installed." })).not.toBeNull();
  expect(screen.getByText("Installed with Doorstop · 0.33.3")).not.toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();
});

it("warns when an assembly patch and Doorstop are both active", () => {
  render(card({ injectionMethod: "both", hookInstalled: true, managerInstalled: true }));
  expect(
    screen.getByText("Installed with the assembly patch and Doorstop · 0.33.3"),
  ).not.toBeNull();
  expect(screen.getByText(/UMM may start twice/)).toBeTruthy();
});

it("keeps a manager without an injection method not installed", () => {
  render(card({ injectionMethod: "none", hookInstalled: false, managerInstalled: true }));
  expect(screen.getByText("Not installed")).not.toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();
});

it("asks for the update when the installed UMM is older than the bundled one", () => {
  const outdated = mapInstallation(
    engineResponseSchema.parse({
      ok: true,
      detected: true,
      gameRunning: false,
      bundledVersion: "0.33.5.0",
      ummUpdateAvailable: true,
      status: {
        appPath: "/Games/ADOFAI",
        managerVersion: "0.32.5.0",
        injectionMethod: "assembly",
        hookInstalled: true,
        managerInstalled: true,
      },
    }),
  );
  render(
    <GameSetupCard
      installation={outdated}
      busy={false}
      loading={false}
      choose={() => {}}
      refresh={() => {}}
    />,
  );
  expect(screen.getByRole("heading", { name: "UMM needs an update." })).toBeTruthy();
  // The assembly patch goes away in this update, so the card explains the new way UMM starts.
  expect(
    screen.getByText(
      "The new UMM leaves the game files alone and starts with the game. It keeps working after Steam verifies or updates the game.",
    ),
  ).toBeTruthy();
  expect(screen.getByText(/Installed with the assembly patch · 0\.32\.5/)).toBeTruthy();
  expect(screen.getByText("· New version 0.33.5")).toBeTruthy();
});

const macLaunch = {
  required: true,
  proton: false,
  state: "missing",
  steamFound: true,
  steamRunning: true,
  accounts: [{ id: "1", personaName: "Planet", mostRecent: true, hasGame: true }],
  selectedAccount: "1",
  accountAmbiguous: false,
  current: "",
  option: '"/Games/run.sh" %command%',
};

it("shows Steam's launch option before a macOS update and says Steam will quit", () => {
  const outdated = mapInstallation(
    engineResponseSchema.parse({
      ok: true,
      detected: true,
      bundledVersion: "0.33.5.0",
      ummUpdateAvailable: true,
      launch: macLaunch,
      status: {
        appPath: "/Games/ADanceOfFireAndIce.app",
        managerVersion: "0.32.5.0",
        injectionMethod: "assembly",
        hookInstalled: true,
        managerInstalled: true,
      },
    }),
  );
  render(
    <GameSetupCard
      installation={outdated}
      busy={false}
      loading={false}
      choose={() => {}}
      refresh={() => {}}
    />,
  );
  expect(screen.getByText("Steam launch option")).toBeTruthy();
  // Steam is open, so the row itself says AMM closes it for a moment.
  expect(
    screen.getByText("Not added yet · AMM briefly quits Steam and adds it during the update"),
  ).toBeTruthy();
});

it("asks only for the launch option while the old patch is kept on purpose", () => {
  const kept = mapInstallation(
    engineResponseSchema.parse({
      ok: true,
      detected: true,
      bundledVersion: "0.33.5.0",
      ummUpdateAvailable: true,
      launch: { ...macLaunch, steamRunning: false },
      status: {
        appPath: "/Games/ADanceOfFireAndIce.app",
        managerVersion: "0.33.5.0",
        injectionMethod: "assembly",
        hookInstalled: true,
        managerInstalled: true,
        doorstopInstalled: false,
        assemblyPatchKept: true,
      },
    }),
  );
  let added = false;
  render(
    <GameSetupCard
      installation={kept}
      busy={false}
      loading={false}
      choose={() => {}}
      refresh={() => {}}
      addLaunchOption={() => {
        added = true;
      }}
    />,
  );
  expect(screen.getByRole("heading", { name: "Steam needs the launch option." })).toBeTruthy();
  expect(screen.queryByText(/both on/i)).toBeNull();
  screen.getByRole("button", { name: "Add" }).click();
  expect(added).toBe(true);
});

it("puts the file check and the launch reminder in the card instead of extra boxes", () => {
  useUmmUpdateStore.setState({ phase: "done", completed: "update", restoreInexact: true });
  const done = mapInstallation(
    engineResponseSchema.parse({
      ok: true,
      detected: true,
      bundledVersion: "0.33.5.0",
      launch: { ...macLaunch, state: "set", steamRunning: false, current: macLaunch.option },
      status: {
        appPath: "/Games/ADanceOfFireAndIce.x86_64",
        managerVersion: "0.33.5.0",
        injectionMethod: "none",
        hookInstalled: false,
        managerInstalled: true,
        doorstopInstalled: true,
      },
    }),
  );
  let verified = false;
  render(
    <GameSetupCard
      installation={done}
      busy={false}
      loading={false}
      choose={() => {}}
      refresh={() => {}}
      platform="linux"
      verifyGameFiles={() => {
        verified = true;
      }}
    />,
  );
  expect(screen.getByText(/Opening the game's executable from its folder/)).toBeTruthy();
  expect(
    screen.getByText("Verifying the game files is recommended", { exact: false }),
  ).toBeTruthy();
  expect(screen.queryByRole("note")).toBeNull();
  screen.getByRole("button", { name: /Verify files/ }).click();
  expect(verified).toBe(true);
});
