import { describe, expect, it } from "vitest";
import i18n from "@/i18n/i18n";
import { ApiError } from "@/shared/errors/api-error";
import {
  formatBytes,
  guideFor,
  shortVersion,
  toUmmFailure,
  type UmmFailureCode,
} from "./umm-update-failure";

function engineError(code: string, rolledBack: boolean | null = true) {
  return new ApiError("Access denied", "operation_failed", {
    code,
    message: "Access denied",
    path: "/game/Managed/UnityModManager/0Harmony.dll",
    detail: "UnauthorizedAccessException: Access denied",
    rolledBack,
    drive: code === "disk_full" ? "D:\\" : null,
    freeBytes: code === "disk_full" ? 2_200_000 : null,
    requiredBytes: code === "disk_full" ? 10_300_000 : null,
  });
}

describe("UMM update failures", () => {
  it("keeps the engine's code, path and what happened to the changed files", () => {
    const restored = toUmmFailure(engineError("access_denied", true));
    expect(restored).toMatchObject({
      code: "access_denied",
      path: "/game/Managed/UnityModManager/0Harmony.dll",
      detail: "UnauthorizedAccessException: Access denied",
      state: "restored",
    });
    expect(toUmmFailure(engineError("access_denied", false)).state).toBe("partial");
    expect(toUmmFailure(engineError("game_files_invalid", null)).state).toBe("unchanged");
    expect(toUmmFailure(engineError("something_new")).code).toBe("unknown");
  });

  it("reads the desktop process codes that arrive before the engine answers", () => {
    expect(toUmmFailure("engine_timeout: The installation engine timed out.")).toMatchObject({
      code: "engine_timeout",
      state: "unknown",
    });
    expect(toUmmFailure("engine_missing: The installation engine is missing.").code).toBe(
      "app_files_missing",
    );
    expect(toUmmFailure(new Error("engine_start_failed: denied")).code).toBe("app_files_missing");
    expect(toUmmFailure("elevation_cancelled: canceled by the user")).toMatchObject({
      code: "elevation_cancelled",
      state: "unchanged",
    });
    expect(toUmmFailure(new ApiError("game_running", "game_running")).code).toBe("game_running");
    expect(toUmmFailure(new Error("boom"))).toMatchObject({ code: "unknown", detail: "boom" });
  });

  it("offers the fix that suits each platform, with the main action last", () => {
    const denied = toUmmFailure(engineError("access_denied"));
    expect(guideFor(denied, "windows").actions).toEqual(["retry", "elevated"]);
    expect(guideFor(denied, "macos")).toMatchObject({
      key: "umm.failure.access_denied_macos",
      actions: ["retry", "openGameFolder"],
    });
    expect(guideFor(denied, "linux").key).toBe("umm.failure.access_denied_linux");
    expect(guideFor(toUmmFailure(engineError("app_management")), "macos").actions).toEqual([
      "appManagement",
    ]);
    expect(guideFor(toUmmFailure(engineError("game_files_invalid")), "windows").actions).toEqual([
      "retry",
      "steamVerify",
    ]);
  });

  it("names the drive and the space it needs when the engine measured them", () => {
    const full = guideFor(toUmmFailure(engineError("disk_full")), "windows");
    expect(full.values).toEqual({ drive: "D:\\", free: "2.1MB", required: "9.8MB" });
    expect(i18n.t(full.reasonKey, { ...full.values, lng: "en" })).toBe(
      "The drive with the game (D:\\) has 2.1MB free. The update needs about 9.8MB.",
    );
    const unmeasured = new ApiError("full", "operation_failed", {
      code: "disk_full",
      message: "full",
      path: null,
      detail: null,
      rolledBack: true,
      drive: "D:\\",
      freeBytes: null,
      requiredBytes: 10_300_000,
    });
    expect(guideFor(toUmmFailure(unmeasured), "windows").reasonKey).toBe(
      "umm.failure.disk_full.reasonPlain",
    );
    expect(formatBytes(512)).toBe("1KB");
  });

  it("has every guide's text in every language", () => {
    const codes: UmmFailureCode[] = [
      "controlled_folder_access",
      "access_denied",
      "app_management",
      "file_in_use",
      "disk_full",
      "game_not_found",
      "game_files_invalid",
      "app_files_missing",
      "launch_unverified",
      "engine_timeout",
      "elevation_cancelled",
      "unknown",
    ];
    for (const lng of ["ko", "en", "zh", "es"]) {
      const bundle = i18n.getResourceBundle(lng, "translation") as Record<string, string>;
      for (const code of codes)
        for (const platform of ["windows", "macos", "linux"]) {
          const guide = guideFor(toUmmFailure(engineError(code)), platform);
          const keys = [
            `${guide.key}.title`,
            `${guide.key}.toast`,
            guide.reasonKey,
            ...Array.from({ length: guide.steps }, (_, i) => `${guide.key}.step${i + 1}`),
            ...guide.actions.map((action) => `umm.action.${action}`),
          ];
          for (const key of keys) expect(bundle[key], `${lng} ${key}`).toBeTruthy();
          expect(
            bundle[`${guide.key}.step${guide.steps + 1}`],
            `${lng} ${guide.key}`,
          ).toBeUndefined();
        }
    }
  });

  it("drops the trailing revision from four-part versions", () => {
    expect(shortVersion("0.32.5.0")).toBe("0.32.5");
    expect(shortVersion("1.0.0.0")).toBe("1.0.0");
    expect(shortVersion("0.33.5")).toBe("0.33.5");
    expect(shortVersion("unreadable")).toBe("unreadable");
    expect(shortVersion(null)).toBe("");
  });
});
