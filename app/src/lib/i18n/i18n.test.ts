import { describe, expect, it } from "vitest";
import { get } from "svelte/store";
import { detectLanguage, lang, languageSetting, parseLanguageSetting, t, MESSAGES } from "./index";
import { en } from "./en";
import { de } from "./de";

describe("detectLanguage", () => {
  it("takes the first preferred language the interface has", () => {
    expect(detectLanguage(["de-DE", "de", "en-US", "en"])).toBe("de");
    expect(detectLanguage(["en-GB", "de"])).toBe("en");
    expect(detectLanguage(["fr-FR", "de-AT", "en"])).toBe("de");
    expect(detectLanguage(["DE"])).toBe("de");
  });

  it("falls back to English", () => {
    expect(detectLanguage([])).toBe("en");
    expect(detectLanguage(["fr-FR", "sw"])).toBe("en");
    expect(detectLanguage(["den"])).toBe("en");
  });
});

describe("parseLanguageSetting", () => {
  it("treats a missing or unknown setting as automatic", () => {
    expect(parseLanguageSetting(null)).toBe("auto");
    expect(parseLanguageSetting("")).toBe("auto");
    expect(parseLanguageSetting("fr")).toBe("auto");
    expect(parseLanguageSetting("de")).toBe("de");
    expect(parseLanguageSetting("en")).toBe("en");
  });
});

describe("language setting", () => {
  it("switches the texts", () => {
    languageSetting.set("de");
    expect(get(lang)).toBe("de");
    expect(get(t).common.close).toBe("Schließen");
    languageSetting.set("en");
    expect(get(t).common.close).toBe("Close");
    languageSetting.set("auto");
    expect(get(t)).toBe(MESSAGES[get(lang)]);
  });
});

/** Every text of a catalog by its path; functions are called with sample arguments. */
function flatten(value: unknown, path: string, out: Map<string, string>): Map<string, string> {
  if (typeof value === "string") out.set(path, value);
  else if (typeof value === "function") out.set(path, String(value(2, 3, "x", "y")));
  else if (value && typeof value === "object") {
    for (const [k, v] of Object.entries(value)) flatten(v, `${path}.${k}`, out);
  }
  return out;
}

describe("German texts", () => {
  const english = flatten(en, "", new Map());
  const german = flatten(de, "", new Map());

  it("cover everything the English texts have", () => {
    // Maps only one language fills (detail labels, editor phrases) are checked below.
    const optional = /^\.(detailLabels|detailValues|editor)\./;
    const missing = [...english.keys()].filter((k) => !german.has(k) && !optional.test(k));
    expect(missing).toEqual([]);
    expect(de.about.shortcuts).toHaveLength(en.about.shortcuts.length);
    expect(de.about.privacy).toHaveLength(en.about.privacy.length);
  });

  it("have no empty text", () => {
    expect([...german].filter(([, text]) => text.trim() === "").map(([k]) => k)).toEqual([]);
  });

  it("use no dashes as punctuation", () => {
    const dashed = [...german].filter(([, text]) => /\s[–—]\s/.test(text)).map(([k]) => k);
    expect(dashed).toEqual([]);
  });
});
