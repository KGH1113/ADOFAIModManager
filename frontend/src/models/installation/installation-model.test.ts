import { describe, expect, it } from "vitest";
import { engineResponseSchema } from "@/schemas/engine/engine-schema";
import { describeUmmUpdate, type InjectionMethod, mapInstallation } from "./installation-model";

function response(
  status: {
    injectionMethod?: InjectionMethod;
    hookInstalled?: boolean;
    managerInstalled?: boolean;
    managerVersion?: string;
  },
  extra: { bundledVersion?: string; ummUpdateAvailable?: boolean } = {},
) {
  return engineResponseSchema.parse({
    ok: true,
    detected: true,
    gameRunning: false,
    status,
    ...extra,
  });
}

describe("installation status", () => {
  it("reads the mods inside the macOS app bundle and what moving them did", () => {
    const empty = mapInstallation(response({ managerInstalled: true }));
    expect(empty.appMods).toEqual([]);
    expect(empty.appModsMove).toBeNull();
    const moved = mapInstallation(
      engineResponseSchema.parse({
        ok: true,
        detected: true,
        appMods: [
          {
            folder: "JALib",
            id: "JALib",
            name: "JALib",
            version: "1.0.0.45",
            alreadyInstalled: true,
          },
        ],
        appModsMove: { moved: 2, kept: 1 },
      }),
    );
    expect(moved.appMods).toEqual([
      { folder: "JALib", id: "JALib", name: "JALib", version: "1.0.0.45", alreadyInstalled: true },
    ]);
    expect(moved.appModsMove).toEqual({ moved: 2, kept: 1 });
  });

  it("treats an active Doorstop deployment as installed", () => {
    const installation = mapInstallation(
      response({
        injectionMethod: "doorstop",
        hookInstalled: false,
        managerInstalled: true,
        managerVersion: "0.33.3.0",
      }),
    );
    expect(installation.injection).toBe("doorstop");
    expect(installation.installed).toBe(true);
    expect(installation.version).toBe("0.33.3.0");
  });

  it("keeps a disabled Doorstop or a BepInEx Doorstop uninstalled", () => {
    const installation = mapInstallation(
      response({ injectionMethod: "none", hookInstalled: false, managerInstalled: true }),
    );
    expect(installation.injection).toBe("none");
    expect(installation.installed).toBe(false);
  });

  it("reports both injection methods and still requires the manager files", () => {
    const both = mapInstallation(
      response({ injectionMethod: "both", hookInstalled: true, managerInstalled: true }),
    );
    expect(both.injection).toBe("both");
    expect(both.installed).toBe(true);
    const missingManager = mapInstallation(
      response({ injectionMethod: "doorstop", hookInstalled: false, managerInstalled: false }),
    );
    expect(missingManager.injection).toBe("doorstop");
    expect(missingManager.installed).toBe(false);
  });

  it("falls back to the assembly hook when an older engine omits the injection method", () => {
    const hooked = mapInstallation(response({ hookInstalled: true, managerInstalled: true }));
    expect(hooked.injection).toBe("assembly");
    expect(hooked.installed).toBe(true);
    const managerOnly = mapInstallation(response({ hookInstalled: false, managerInstalled: true }));
    expect(managerOnly.installed).toBe(false);
  });

  it("offers a UMM update only for an installed UMM the engine marks as outdated", () => {
    const old = {
      injectionMethod: "assembly",
      managerInstalled: true,
      managerVersion: "0.32.5.0",
    } as const;
    const outdated = mapInstallation(
      response(old, { bundledVersion: "0.33.5.0", ummUpdateAvailable: true }),
    );
    expect(outdated.updateAvailable).toBe(true);
    expect(describeUmmUpdate(outdated)).toBe("0.32.5 → 0.33.5");
    const current = mapInstallation(response(old, { bundledVersion: "0.33.5.0" }));
    expect(current.updateAvailable).toBe(false);
    const hookRemoved = mapInstallation(
      response(
        { injectionMethod: "none", managerInstalled: true, managerVersion: "0.32.5.0" },
        { bundledVersion: "0.33.5.0", ummUpdateAvailable: true },
      ),
    );
    expect(hookRemoved.updateAvailable).toBe(false);
  });

  it("shows only the new version when the installed one is unknown or the same", () => {
    expect(describeUmmUpdate({ version: "unreadable", bundledVersion: "0.33.5.0" })).toBe("0.33.5");
    expect(describeUmmUpdate({ version: null, bundledVersion: "0.33.5.0" })).toBe("0.33.5");
    expect(describeUmmUpdate({ version: "0.33.5.0", bundledVersion: "0.33.5.0" })).toBe("0.33.5");
  });
});
