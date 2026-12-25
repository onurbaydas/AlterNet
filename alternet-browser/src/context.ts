import { createContext, useContext } from "react";
import type { Lang, Strings } from "./i18n";
import type { AppState, NetworkStatus } from "./lib/api";
import type { Entry, TabStore } from "./lib/tabs";
import type { Theme } from "./lib/theme";

export interface ToastAction {
  label: string;
  run: () => void;
}

/** What every part of the interface needs before and after the start. */
export interface Ui {
  t: Strings;
  lang: Lang;
  setLang: (lang: Lang) => void;
  theme: Theme;
  setTheme: (theme: Theme) => void;
  toast: (text: string, action?: ToastAction) => void;
  /** Shows a rejected command as a message. */
  fail: (error: unknown) => void;
  copy: (text: string) => void;
}

/** What the views need while the browser runs. */
export interface Browser {
  state: AppState;
  refreshState: () => Promise<void>;
  store: TabStore;
  visit: (entry: Entry) => void;
  openSite: (address: string) => void;
  network: NetworkStatus | null;
  refreshNetwork: () => Promise<void>;
  scripts: boolean;
  setScripts: (enabled: boolean) => Promise<void>;
}

export const UiContext = createContext<Ui | null>(null);
export const BrowserContext = createContext<Browser | null>(null);

export function useUi(): Ui {
  const ui = useContext(UiContext);
  if (!ui) throw new Error("UiContext is missing");
  return ui;
}

export function useBrowser(): Browser {
  const browser = useContext(BrowserContext);
  if (!browser) throw new Error("BrowserContext is missing");
  return browser;
}
