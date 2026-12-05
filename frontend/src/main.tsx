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
  const api = preview
    ? (await import("@/mocks/create-mock-api")).createMockApi()
    : createProductionApi(createTauriClient());
  if (preview) {
    const params = new URLSearchParams(location.search);
    const concept = params.get("element");
    if (
      ["quick", "explore", "guide", "showcase", "studio", "tour", "first-run"].includes(
        concept ?? "",
      )
    ) {
      const { usePreferences } = await import("@/state/preferences/preferences-store");
      const game = await api.installation.load(null);
      if (game.gamePath) {
        await api.installation.execute(game.gamePath, "install");
        if (concept === "first-run") {
          const { tufDownloadUrl } = await import("@/models/catalog/catalog-model");
          const elementMod = await api.catalog.details("element");
          const token = await api.catalog.download(
            tufDownloadUrl("element", elementMod.version),
            crypto.randomUUID(),
          );
          await api.mods.install(game.gamePath, { token });
        }
      }
      const language = params.get("lang");
      usePreferences.setState({
        hydrated: true,
        welcomeOpen: true,
        onboarding: { step: "element", readyBack: "modSettings" },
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
