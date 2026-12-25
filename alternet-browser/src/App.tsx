import { listen } from "@tauri-apps/api/event";
import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { BrowserWindow } from "./BrowserWindow";
import { FailedScreen, StartingScreen, UnlockScreen } from "./components/BootScreens";
import { Icon } from "./components/Icon";
import { UiContext, type ToastAction, type Ui } from "./context";
import { detectLang, saveLang, strings, type Lang } from "./i18n";
import { api, toApiError, type AppState } from "./lib/api";
import { applyTheme, loadTheme, type Theme } from "./lib/theme";

const DemoNotice = import.meta.env.VITE_DEMO ? lazy(() => import("./demo/DemoNotice")) : null;

interface Toast {
  id: number;
  text: string;
  action?: ToastAction;
}

const TOAST_MS = 6000;
const POLL_MS = 1000;

export function App() {
  const [lang, setLangState] = useState<Lang>(detectLang);
  const [theme, setThemeState] = useState<Theme>(loadTheme);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [state, setState] = useState<AppState | null>(null);
  const lastToast = useRef(0);
  const t = strings(lang);

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  const dismiss = useCallback((id: number) => setToasts((all) => all.filter((x) => x.id !== id)), []);
  const toast = useCallback(
    (text: string, action?: ToastAction) => {
      const id = ++lastToast.current;
      setToasts((all) => [...all.slice(-2), { id, text, action }]);
      setTimeout(() => dismiss(id), TOAST_MS);
    },
    [dismiss],
  );

  const ui = useMemo<Ui>(
    () => ({
      t,
      lang,
      setLang: (next) => {
        saveLang(next);
        setLangState(next);
      },
      theme,
      setTheme: (next) => {
        applyTheme(next);
        setThemeState(next);
      },
      toast,
      fail: (error) => {
        const { code, message } = toApiError(error);
        toast(message ? `${t.errors[code].title}: ${message}` : t.errors[code].title);
      },
      copy: (text) => {
        navigator.clipboard.writeText(text).then(
          () => toast(t.common.copied),
          () => toast(t.common.copyFailed),
        );
      },
    }),
    [t, lang, theme, toast],
  );

  const refreshState = useCallback(async () => {
    try {
      setState(await api.appState());
    } catch {
      /* the next poll or event brings the state */
    }
  }, []);

  useEffect(() => {
    void refreshState();
    const stop = listen<AppState>("app-state", (event) => setState(event.payload));
    return () => void stop.then((off) => off());
  }, [refreshState]);

  const waiting = !state || state.phase === "starting";
  useEffect(() => {
    if (!waiting) return;
    const timer = setInterval(refreshState, POLL_MS);
    return () => clearInterval(timer);
  }, [waiting, refreshState]);

  return (
    <UiContext value={ui}>
      {waiting && <StartingScreen />}
      {state?.phase === "locked" && <UnlockScreen onState={setState} />}
      {state?.phase === "failed" && <FailedScreen error={state.error} onState={setState} />}
      {state?.phase === "ready" && <BrowserWindow state={state} refreshState={refreshState} />}
      <div className="toasts" role="status" aria-live="polite">
        {toasts.map(({ id, text, action }) => (
          <div key={id} className="toast">
            <span>{text}</span>
            {action && (
              <button
                type="button"
                onClick={() => {
                  action.run();
                  dismiss(id);
                }}
              >
                {action.label}
              </button>
            )}
            <button type="button" className="toast-close" aria-label={t.common.dismiss} onClick={() => dismiss(id)}>
              <Icon name="close" size={14} />
            </button>
          </div>
        ))}
      </div>
      {DemoNotice && (
        <Suspense>
          <DemoNotice />
        </Suspense>
      )}
    </UiContext>
  );
}
