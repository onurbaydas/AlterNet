import { readStored, writeStored } from "./storage";

export type Theme = "system" | "light" | "dark";
export const THEMES: readonly Theme[] = ["system", "light", "dark"];

const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

export function loadTheme(): Theme {
  const saved = readStored("theme");
  return THEMES.find((t) => t === saved) ?? "system";
}

export function isDark(theme: Theme): boolean {
  return theme === "system" ? systemDark.matches : theme === "dark";
}

function paint(theme: Theme) {
  document.documentElement.dataset.theme = isDark(theme) ? "dark" : "light";
}

export function applyTheme(theme: Theme) {
  writeStored("theme", theme);
  paint(theme);
}

/** Paints the saved theme before the first render and follows the system afterwards. */
export function initTheme() {
  paint(loadTheme());
  systemDark.addEventListener("change", () => paint(loadTheme()));
}
