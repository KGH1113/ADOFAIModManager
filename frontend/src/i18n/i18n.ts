import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import en from "./locales/en/common.json";
import enTour from "./locales/en/element-tour.json";
import es from "./locales/es/common.json";
import esTour from "./locales/es/element-tour.json";
import ko from "./locales/ko/common.json";
import koTour from "./locales/ko/element-tour.json";
import zh from "./locales/zh/common.json";
import zhTour from "./locales/zh/element-tour.json";
export function resolveLanguage(language: string) {
  const candidate = language === "system" ? navigator.language : language;
  return candidate.startsWith("ko")
    ? "ko"
    : candidate.startsWith("zh")
      ? "zh"
      : candidate.startsWith("es")
        ? "es"
        : "en";
}
void i18n.use(initReactI18next).init({
  showSupportNotice: false,
  resources: {
    en: { translation: { ...en, ...enTour } },
    es: { translation: { ...es, ...esTour } },
    ko: { translation: { ...ko, ...koTour } },
    zh: { translation: { ...zh, ...zhTour } },
  },
  lng: resolveLanguage("system"),
  fallbackLng: "en",
  keySeparator: false,
  interpolation: { escapeValue: false },
});
export default i18n;
