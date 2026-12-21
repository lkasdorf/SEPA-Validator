import { derived, writable } from "svelte/store";
import { en, type Messages } from "./en";
import { de } from "./de";

export type { Messages };

/** Languages the interface is translated to. */
export type Lang = "en" | "de";
/** The setting: a fixed language, or "auto" for the system language. */
export type LanguageSetting = "auto" | Lang;

export const MESSAGES: Record<Lang, Messages> = { en, de };
/** Each language's name in that language, for the language picker. */
export const LANGUAGE_NAMES: Record<Lang, string> = { en: "English", de: "Deutsch" };
export const LANGUAGES = Object.keys(MESSAGES) as Lang[];

const KEY = "sepa-validator.language";

/** The first preferred language the interface has (`navigator.languages`
 *  order, "de-AT" counts as German); English if there is none. */
export function detectLanguage(preferred: readonly string[]): Lang {
  for (const tag of preferred) {
    const base = tag.toLowerCase().split("-")[0];
    if (base === "de" || base === "en") return base;
  }
  return "en";
}

/** The stored setting. Unknown or missing values count as "auto". */
export function parseLanguageSetting(raw: string | null): LanguageSetting {
  return raw === "en" || raw === "de" ? raw : "auto";
}

function storage(): Storage | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

function systemLanguages(): readonly string[] {
  const nav = globalThis.navigator;
  return nav?.languages?.length ? nav.languages : nav?.language ? [nav.language] : [];
}

/** The language of the system (the WebView reports the Windows display language). */
export const systemLanguage: Lang = detectLanguage(systemLanguages());

/** The language chosen in the settings ("auto" by default). */
export const languageSetting = writable<LanguageSetting>(parseLanguageSetting(storage()?.getItem(KEY) ?? null));

languageSetting.subscribe((setting) => {
  try {
    storage()?.setItem(KEY, setting);
  } catch {
    /* storage unavailable: the setting lasts for this session */
  }
});

/** The language in use. */
export const lang = derived(languageSetting, ($s): Lang => ($s === "auto" ? systemLanguage : $s));

/** The interface texts in the current language: `$t.toolbar.schemas`. */
export const t = derived(lang, ($lang) => MESSAGES[$lang]);
