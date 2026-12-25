import { useSyncExternalStore } from "react";
import { encodePath, joinAddress, splitAddress } from "./address";
import { api, toApiError, type ApiError, type Opened, type SiteInfo } from "./api";

export const VIEWS = [
  "start",
  "discover",
  "boards",
  "publish",
  "names",
  "library",
  "network",
  "settings",
] as const;
export type ViewId = (typeof VIEWS)[number];

export type Entry =
  | { kind: "view"; view: ViewId; arg?: string }
  /** `host` stays as typed (key or name), so names are resolved again on reload. */
  | { kind: "site"; host: string; path: string };

export interface Load {
  /** Identifies one load; also the key of the frame that shows it. */
  seq: number;
  status: "idle" | "loading" | "ready" | "failed";
  opened: Opened | null;
  /** The encrypted site that waits for its passphrase. */
  locked: SiteInfo | null;
  error: ApiError | null;
}

export interface Tab {
  id: number;
  entries: Entry[];
  index: number;
  load: Load;
  pageTitle: string;
}

interface State {
  tabs: Tab[];
  active: number;
}

const MAX_ENTRIES = 100;
const MAX_TITLE = 200;
const MAX_PATH = 2048;
/** A page that changes its path faster than this only replaces the last entry. */
const MIN_NAV_MS = 300;

export const START: Entry = { kind: "view", view: "start" };
const IDLE: Load = { seq: 0, status: "idle", opened: null, locked: null, error: null };

export function siteEntry(address: string): Entry {
  return { kind: "site", ...splitAddress(address) };
}

export function entryOf(tab: Tab): Entry {
  return tab.entries[tab.index] ?? START;
}

export class TabStore {
  private state: State;
  private listeners = new Set<() => void>();
  private lastId = 1;
  private lastSeq = 0;
  /** Loads whose frame has reported its first page, with the time of the last report. */
  private reported = new Map<number, number>();

  constructor() {
    this.state = { tabs: [this.create(START)], active: 1 };
  }

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  snapshot = () => this.state;

  get activeTab(): Tab {
    const { tabs, active } = this.state;
    return tabs.find((t) => t.id === active) ?? (tabs[0] as Tab);
  }

  private create(entry: Entry): Tab {
    return { id: this.lastId++, entries: [entry], index: 0, load: IDLE, pageTitle: "" };
  }

  private set(state: State) {
    this.state = state;
    this.listeners.forEach((notify) => notify());
  }

  private patch(id: number, change: Partial<Tab>) {
    this.set({
      ...this.state,
      tabs: this.state.tabs.map((t) => (t.id === id ? { ...t, ...change } : t)),
    });
  }

  private find(id: number): Tab | undefined {
    return this.state.tabs.find((t) => t.id === id);
  }

  open(entry: Entry = START) {
    const tab = this.create(entry);
    this.set({ tabs: [...this.state.tabs, tab], active: tab.id });
    void this.load(tab.id, false);
  }

  close(id: number) {
    const { tabs, active } = this.state;
    const at = tabs.findIndex((t) => t.id === id);
    if (at < 0) return;
    const rest = tabs.filter((t) => t.id !== id);
    if (rest.length === 0) rest.push(this.create(START));
    const next = rest[Math.min(at, rest.length - 1)] as Tab;
    this.set({ tabs: rest, active: id === active ? next.id : active });
  }

  activate(id: number) {
    this.set({ ...this.state, active: id });
  }

  /** Activates the tab `delta` places further, wrapping around. */
  cycle(delta: number) {
    const { tabs, active } = this.state;
    const at = tabs.findIndex((t) => t.id === active);
    const next = tabs[(at + delta + tabs.length) % tabs.length];
    if (next) this.activate(next.id);
  }

  visit(entry: Entry) {
    const tab = this.activeTab;
    const entries = [...tab.entries.slice(0, tab.index + 1), entry].slice(-MAX_ENTRIES);
    this.patch(tab.id, { entries, index: entries.length - 1 });
    void this.load(tab.id, false);
  }

  go(delta: number) {
    const tab = this.activeTab;
    const index = tab.index + delta;
    if (index < 0 || index >= tab.entries.length) return;
    this.patch(tab.id, { index });
    void this.load(tab.id, false);
  }

  reload(id = this.state.active) {
    void this.load(id, true);
  }

  stop() {
    const tab = this.activeTab;
    if (tab.load.status !== "loading") return;
    // The pending answer no longer matches the sequence and is dropped.
    this.patch(tab.id, { load: { ...IDLE, seq: ++this.lastSeq } });
  }

  private async load(id: number, fresh: boolean) {
    const tab = this.find(id);
    if (!tab) return;
    const entry = entryOf(tab);
    const seq = ++this.lastSeq;
    this.reported.delete(tab.load.seq);
    if (entry.kind === "view") {
      this.patch(id, { load: { ...IDLE, seq }, pageTitle: "" });
      return;
    }
    this.patch(id, { load: { ...IDLE, seq, status: "loading" }, pageTitle: "" });
    const load: Load = { ...IDLE, seq, status: "failed" };
    try {
      const opened = await api.openAddress(joinAddress(entry.host, entry.path), fresh);
      if (opened.site.encrypted && !opened.unlocked) {
        load.locked = opened.site;
      } else {
        load.status = "ready";
        load.opened = opened;
      }
    } catch (e) {
      load.error = toApiError(e);
    }
    if (this.find(id)?.load.seq === seq) this.patch(id, { load });
  }

  /** A frame reports the page it shows. Only the path and the title can change. */
  pageShown(id: number, seq: number, rawPath: string, title: string) {
    const tab = this.find(id);
    if (!tab || tab.load.seq !== seq) return;
    const entry = entryOf(tab);
    if (entry.kind !== "site" || !rawPath.startsWith("/") || rawPath.length > MAX_PATH) return;
    const path = encodePath(rawPath.split(/[?#]/)[0] ?? "");
    const pageTitle = title.slice(0, MAX_TITLE);
    const last = this.reported.get(seq);
    this.reported.set(seq, Date.now());
    if (path === entry.path) {
      this.patch(id, { pageTitle });
      return;
    }
    if (last === undefined || Date.now() - last < MIN_NAV_MS) {
      const entries = tab.entries.map((e, i) => (i === tab.index ? { ...entry, path } : e));
      this.patch(id, { entries, pageTitle });
      return;
    }
    const entries = [...tab.entries.slice(0, tab.index + 1), { ...entry, path }].slice(-MAX_ENTRIES);
    this.patch(id, { entries, index: entries.length - 1, pageTitle });
  }

  /** Reflects a change the user made to the shown site without loading it again. */
  updateSite(address: string, change: Partial<Pick<Opened, "pinned" | "name">>) {
    this.set({
      ...this.state,
      tabs: this.state.tabs.map((t) =>
        t.load.opened?.site.address === address
          ? { ...t, load: { ...t.load, opened: { ...t.load.opened, ...change } } }
          : t,
      ),
    });
  }
}

export function useTabs(store: TabStore): State {
  return useSyncExternalStore(store.subscribe, store.snapshot);
}
