// The UI's language: Hay Day's languages, one file each, loaded when used.
// Follows the phone unless the user picked one in Settings.
import en, { type MessageKey, type Messages } from "./en";

type Module = { default: Messages };
type Language = { name: string; load: () => Promise<Module> };

/** By BCP 47 tag, in the order the picker shows them. */
export const languages = {
  en: { name: "English", load: async () => ({ default: en }) },
  id: { name: "Bahasa Indonesia", load: () => import("./id") },
  ms: { name: "Bahasa Melayu", load: () => import("./ms") },
  da: { name: "Dansk", load: () => import("./da") },
  de: { name: "Deutsch", load: () => import("./de") },
  es: { name: "Español", load: () => import("./es") },
  fr: { name: "Français", load: () => import("./fr") },
  it: { name: "Italiano", load: () => import("./it") },
  nl: { name: "Nederlands", load: () => import("./nl") },
  nb: { name: "Norsk", load: () => import("./nb") },
  pt: { name: "Português", load: () => import("./pt") },
  fi: { name: "Suomi", load: () => import("./fi") },
  sv: { name: "Svenska", load: () => import("./sv") },
  vi: { name: "Tiếng Việt", load: () => import("./vi") },
  tr: { name: "Türkçe", load: () => import("./tr") },
  ru: { name: "Русский", load: () => import("./ru") },
  ar: { name: "العربية", load: () => import("./ar") },
  th: { name: "ไทย", load: () => import("./th") },
  ko: { name: "한국어", load: () => import("./ko") },
  ja: { name: "日本語", load: () => import("./ja") },
  "zh-Hans": { name: "简体中文", load: () => import("./zh-Hans") },
  "zh-Hant": { name: "繁體中文", load: () => import("./zh-Hant") },
} satisfies Record<string, Language>;

export type Locale = keyof typeof languages;
export type Params = Record<string, string | number>;

const STORAGE_KEY = "language";
const isLocale = (tag: string | null): tag is Locale => tag !== null && Object.hasOwn(languages, tag);

/** The language for a system language tag such as `pt-BR`, if there is one. */
function match(tag: string): Locale | null {
  const [language, ...rest] = tag.toLowerCase().split("-");
  if (language === "zh") {
    if (rest.includes("hans")) return "zh-Hans";
    return rest.some((part) => ["hant", "tw", "hk", "mo"].includes(part)) ? "zh-Hant" : "zh-Hans";
  }
  if (language === "no" || language === "nn") return "nb";
  // Java's old code for Indonesian, which some Android versions still report.
  if (language === "in") return "id";
  return isLocale(language) ? language : null;
}

function systemLocale(): Locale {
  for (const tag of navigator.languages) {
    const locale = match(tag);
    if (locale) return locale;
  }
  return "en";
}

class I18n {
  #messages = $state.raw<Messages>(en);
  locale = $state<Locale>("en");
  /** The user's pick, or null to follow the phone. */
  choice = $state<Locale | null>(null);
  #latest = 0;

  /** The tag for dates and numbers: the phone's own, with its region, if it is this language. */
  formatTag = $derived(navigator.languages.find((tag) => match(tag) === this.locale) ?? this.locale);

  /** Call before the first render. */
  async start() {
    const saved = localStorage.getItem(STORAGE_KEY);
    this.choice = isLocale(saved) ? saved : null;
    window.addEventListener("languagechange", () => void this.#apply());
    await this.#apply();
  }

  async choose(choice: Locale | null) {
    this.choice = choice;
    if (choice) localStorage.setItem(STORAGE_KEY, choice);
    else localStorage.removeItem(STORAGE_KEY);
    await this.#apply();
  }

  async #apply() {
    const locale = this.choice ?? systemLocale();
    const turn = ++this.#latest;
    const { default: messages } = await languages[locale].load();
    // A later choice may have loaded faster.
    if (turn !== this.#latest) return;
    this.#messages = messages;
    this.locale = locale;
    document.documentElement.lang = locale;
    document.documentElement.dir = locale === "ar" ? "rtl" : "ltr";
  }

  template(key: MessageKey): string {
    return this.#messages[key];
  }
}

export const i18n = new I18n();

/** Put the values in a text's `{name}` places. */
export function fill(text: string, params?: Params): string {
  if (!params) return text;
  return text.replace(/\{(\w+)\}/g, (place, name: string) => {
    const value = params[name];
    if (value === undefined) return place;
    // Isolated, so that a file name does not reorder Arabic text around it. Not
    // numbers: a version belongs to the name before it.
    return i18n.locale === "ar" && /[a-z]/i.test(String(value)) ? `\u2068${value}\u2069` : String(value);
  });
}

export function t(key: MessageKey, params?: Params): string {
  return fill(i18n.template(key), params);
}
