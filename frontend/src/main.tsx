import { QueryClientProvider } from "@tanstack/react-query";
import { isTauri } from "@tauri-apps/api/core";
import React from "react";
import ReactDOM from "react-dom/client";
import { ApiProvider } from "@/api/app-api-provider";
import { createProductionApi } from "@/api/create-production-api";
import { AppRoot } from "@/app/app-root";
import { ManagerProvider } from "@/app/manager-provider";
import { queryClient } from "@/app/query-client";
import { UpdateProvider } from "@/components/updates/update-provider";
import i18n from "@/i18n/i18n";
import { createTauriClient } from "@/shared/clients/tauri-client";
import "./index.css";

const linux = /linux/i.test(navigator.userAgent) && !/android/i.test(navigator.userAgent);
if (linux) document.documentElement.classList.add("platform-linux");

// Each subset of the Linux emoji font loads only when its first emoji appears,
// and WebKit draws that emoji with the system color font in the meantime.
// Finish loading every subset before rendering so the color font is never used.
async function loadLinuxEmojiFont() {
  const faces = [...document.fonts].filter(
    (face) => face.family.replace(/["']/g, "") === "Noto Emoji Variable",
  );
  await Promise.race([
    Promise.allSettled(faces.map((face) => face.load())),
    new Promise((resolve) => setTimeout(resolve, 3000)),
  ]);
}

async function main() {
  const element = document.getElementById("root");
  if (!element) throw new Error("Application root is missing");
  if (linux) await loadLinuxEmojiFont();
  const root = ReactDOM.createRoot(element);
  const preview =
    import.meta.env.DEV && new URLSearchParams(location.search).get("preview") === "1";
  if (!isTauri() && !preview) {
    root.render(
      <div className="desktop-required">
        <img src="/assets/app-icon.png" alt="" width={64} height={64} />
        <h1>ADOFAI Mod Manager</h1>
        <p>{i18n.t("desktop.required")}</p>
        {import.meta.env.DEV && <a href="?preview=1">Browser preview</a>}
      </div>,
    );
    return;
  }
  // ?preview=1&umm=old starts the mock game on the UMM that earlier app versions installed.
  const api = preview
    ? (await import("@/mocks/create-mock-api")).createMockApi({
        outdatedUmm: new URLSearchParams(location.search).get("umm") === "old",
        // &ummError=access_denied (any engine failure code) fails the first install or update.
        ummFailure: new URLSearchParams(location.search).get("ummError"),
        // &restore=inexact says the old patch came out without a clean backup.
        restoreInexact: new URLSearchParams(location.search).get("restore") === "inexact",
        // &appMods=empty or &appMods=mixed puts mods inside the app bundle, as UMM's own
        // macOS installer does; &moveError=app_management fails the first move of them.
        appMods: (["empty", "mixed"] as const).find(
          (value) => value === new URLSearchParams(location.search).get("appMods"),
        ),
        moveFailure: new URLSearchParams(location.search).get("moveError"),
        // &launch=windows also reports Windows, for its failure guides.
        platform:
          new URLSearchParams(location.search).get("launch") === "windows" ? "windows" : "macos",
        // macOS with Steam open by default; &launch=windows needs no launch option.
        // &steamAccounts=2 asks for the account, &steamStuck=1 keeps Steam open, and
        // &launchReason=steam_option_conflict (any reason code) makes AMM unable to write it.
        launch: {
          mode:
            new URLSearchParams(location.search).get("launch") === "windows" ? "windows" : "steam",
          accounts: Number(new URLSearchParams(location.search).get("steamAccounts") ?? 1),
          stuck: new URLSearchParams(location.search).get("steamStuck") === "1",
          reason: new URLSearchParams(location.search).get("launchReason"),
        },
      })
    : createProductionApi(createTauriClient());
  if (preview) {
    // Development shortcut to one welcome step with UMM installed in the mock game:
    // ?preview=1&step=route, &step=element, &step=effects&route=jrp, plus &lang=ko.
    const params = new URLSearchParams(location.search);
    const { onboardingSteps } = await import("@/models/onboarding/onboarding-model");
    const step = onboardingSteps.find((name) => name === params.get("step"));
    if (step) {
      const { usePreferences } = await import("@/state/preferences/preferences-store");
      const game = await api.installation.load(null);
      if (game.gamePath) await api.installation.execute(game.gamePath, "install");
      const route = params.get("route");
      const language = params.get("lang");
      usePreferences.setState({
        hydrated: true,
        welcomeOpen: true,
        onboarding: {
          step,
          readyBack: "installation",
          ...((route === "element" || route === "jrp") && { route }),
        },
        ...((language === "ko" || language === "en" || language === "es" || language === "zh") && {
          language,
        }),
      });
    }
  }
  root.render(
    <React.StrictMode>
      <QueryClientProvider client={queryClient}>
        <ApiProvider api={api}>
          <ManagerProvider>
            <UpdateProvider>
              <AppRoot preview={preview} />
            </UpdateProvider>
          </ManagerProvider>
        </ApiProvider>
      </QueryClientProvider>
    </React.StrictMode>,
  );
}
void main();
