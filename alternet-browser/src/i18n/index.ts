import { readStored, writeStored } from "../lib/storage";
import { en } from "./en";
import { tr } from "./tr";

export type Lang = "en" | "tr";

/** English defines the shape. `tr` is typed with it, so a missing or an extra key does not compile. */
export type Strings = typeof en;

const dictionaries: Record<Lang, Strings> = { en, tr };

export function detectLang(): Lang {
  const saved = readStored("lang");
  if (saved === "en" || saved === "tr") return saved;
  return navigator.language.toLowerCase().startsWith("tr") ? "tr" : "en";
}

export function saveLang(lang: Lang) {
  writeStored("lang", lang);
}

export function strings(lang: Lang): Strings {
  return dictionaries[lang];
}
