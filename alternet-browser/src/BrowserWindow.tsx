import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Rail } from "./components/Rail";
import { SitePage } from "./components/SitePage";
import { SitePanel } from "./components/SitePanel";
import { StatusBar } from "./components/StatusBar";
import { TabStrip } from "./components/TabStrip";
import { Toolbar, toggleTabBookmark } from "./components/Toolbar";
import { UpdateChecker } from "./components/UpdateChecker";
import { BrowserContext, useUi, type Browser } from "./context";
import { api, type AppState, type NetworkStatus } from "./lib/api";
import { entryOf, siteEntry, TabStore, useTabs, type Entry, type Tab } from "./lib/tabs";
import { TabVisible } from "./lib/useLoad";
import { View } from "./views/View";

const NETWORK_POLL_MS = 5000;

export function BrowserWindow({ state, refreshState }: { state: AppState; refreshState: () => Promise<void> }) {
  const { fail } = useUi();
  const [store] = useState(() => new TabStore());
  const { tabs, active } = useTabs(store);
  const tab = store.activeTab;
  const [network, setNetwork] = useState<NetworkStatus | null>(null);
  const [scripts, setScriptsState] = useState(state.privacy !== "tor");
  const [panelOpen, setPanelOpen] = useState(false);
  const addressInput = useRef<HTMLInputElement>(null);

  const visit = useCallback((entry: Entry) => store.visit(entry), [store]);
  const openSite = useCallback((address: string) => store.visit(siteEntry(address)), [store]);

  const refreshNetwork = useCallback(async () => {
    try {
      setNetwork(await api.networkStatus());
    } catch {
      setNetwork(null);
    }
  }, []);

  const setScripts = useCallback(
    async (enabled: boolean) => {
      try {
        await api.setScripts(enabled);
        setScriptsState(enabled);
        if (entryOf(store.activeTab).kind === "site") store.reload();
      } catch (error) {
        fail(error);
      }
    },
    [store, fail],
  );

  // Runs once: the initial script setting, and links the app was started with.
  const initialScripts = useRef(scripts);
  useEffect(() => {
    api
      .setScripts(initialScripts.current)
      .then(() => api.takePendingLink())
      .then((link) => {
        if (link) store.visit(siteEntry(link));
      })
      .catch(() => undefined);
    const stop = listen<string>("deep-link", (event) => store.open(siteEntry(event.payload)));
    return () => void stop.then((off) => off());
  }, [store]);

  useEffect(() => {
    void refreshNetwork();
    const timer = setInterval(refreshNetwork, NETWORK_POLL_MS);
    return () => clearInterval(timer);
  }, [refreshNetwork]);

  // An app is used through the panel, so the panel opens with it.
  const isApp = tab.load.opened?.isApp ?? false;
  useEffect(() => {
    if (isApp) setPanelOpen(true);
  }, [isApp, active]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const action = shortcut(event);
      if (!action) return;
      event.preventDefault();
      if (document.querySelector("dialog[open]")) return;
      if (action === "address") addressInput.current?.focus();
      else if (action === "bookmark") toggleTabBookmark(store.activeTab);
      else action(store);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [store]);

  const browser = useMemo<Browser>(
    () => ({ state, refreshState, store, visit, openSite, network, refreshNetwork, scripts, setScripts }),
    [state, refreshState, store, visit, openSite, network, refreshNetwork, scripts, setScripts],
  );

  const entry = entryOf(tab);
  const { opened } = tab.load;

  return (
    <BrowserContext value={browser}>
      <div className="window">
        <TabStrip />
        <Toolbar
          tab={tab}
          inputRef={addressInput}
          panelOpen={panelOpen && opened !== null}
          onTogglePanel={() => setPanelOpen(!panelOpen)}
        />
        <Rail />
        <main className="content">
          {tabs.map((x) => (
            <TabPanel key={x.id} tab={x} active={x.id === active} />
          ))}
        </main>
        {panelOpen && opened && entry.kind === "site" && (
          <SitePanel key={`${tab.id} ${opened.site.address}`} opened={opened} path={entry.path} onClose={() => setPanelOpen(false)} />
        )}
        <StatusBar />
      </div>
      <UpdateChecker privacy={state.privacy} />
    </BrowserContext>
  );
}

/** Tabs in the background stay mounted, so pages and forms keep their state. */
function TabPanel({ tab, active }: { tab: Tab; active: boolean }) {
  const entry = entryOf(tab);
  return (
    <div
      className="tabpanel"
      role="tabpanel"
      id={`panel-${tab.id}`}
      aria-labelledby={`tab-${tab.id}`}
      hidden={!active}
    >
      {entry.kind === "view" ? (
        <TabVisible value={active}>
          <View view={entry.view} arg={entry.arg} />
        </TabVisible>
      ) : (
        <SitePage tab={tab} active={active} />
      )}
    </div>
  );
}

type Action = "address" | "bookmark" | ((store: TabStore) => void);

function shortcut(event: KeyboardEvent): Action | null {
  if (event.altKey && !event.ctrlKey && !event.metaKey) {
    // On macOS these keys move the cursor by words.
    if (navigator.platform.startsWith("Mac") && (event.target as Element).matches("input, textarea")) return null;
    if (event.key === "ArrowLeft") return (store) => store.go(-1);
    if (event.key === "ArrowRight") return (store) => store.go(1);
    return null;
  }
  if (!(event.ctrlKey || event.metaKey) || event.altKey) return null;
  if (event.key === "Tab") return (store) => store.cycle(event.shiftKey ? -1 : 1);
  if (event.shiftKey) return null;
  switch (event.key.toLowerCase()) {
    case "t":
      return (store) => store.open();
    case "w":
      return (store) => store.close(store.activeTab.id);
    case "l":
      return "address";
    case "r":
      return (store) => {
        if (entryOf(store.activeTab).kind === "site") store.reload();
      };
    case "d":
      return "bookmark";
    default:
      return null;
  }
}
