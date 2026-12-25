/**
 * Simulated backend for the browser demo (`npm run build:demo`).
 *
 * It answers the same commands as the desktop application from memory. The
 * regular build does not contain this module. Nothing here uses a network.
 */
import { mockIPC } from "@tauri-apps/api/mocks";
import pkg from "../../package.json";
import { detectLang } from "../i18n";
import { isKey, NAME, splitAddress } from "../lib/address";
import type {
  AppRun, AppState, AppView, Capability, ErrorCode, NamesView, NetworkStatus, Opened, Pin, PostView, Published,
  PublishRequest, Settings, SiteInfo,
} from "../lib/api";
import { readStored, writeStored } from "../lib/storage";
import { pageUrl } from "./page";
import { BOARDS, type DemoPost } from "./posts";
import { ADDRESS, SITES, type DemoSite } from "./sites";

// The browser cannot receive links from other programs, so the demo offers these pages instead.
const ALTERCHAT_DEMO = "https://onurbaydas.github.io/AlterChat/?link=";
const GIB = 1024 ** 3;
const now = () => Math.floor(Date.now() / 1000);
const started = now();
const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

function fail(code: ErrorCode, message: string): never {
  throw { code, message };
}

// ─── State ──────────────────────────────────────────────────────────────────

const sites = new Map(SITES.map((s) => [s.address, s]));
const pinned = new Set<string>([ADDRESS.kitchen, ADDRESS.library, ADDRESS.photos, ADDRESS.docs, ADDRESS.weather, ADDRESS.words]);
const visited = new Set<string>(pinned);
const unlocked = new Set<string>();
const names = new Map<string, string>([
  ["fieldnote", ADDRESS.fieldnote],
  ["library", ADDRESS.library],
  ["maya", ADDRESS.kitchen],
  ["walks", ADDRESS.photos],
  ["words", ADDRESS.words],
]);
const trusted = new Set<string>([ADDRESS.kitchen, ADDRESS.photos]);
const zones = new Map<string, string | null>([["tools", ADDRESS.words], ["old", null]]);
/** Names that the trusted people share. */
const sharedNames: Record<string, Record<string, string>> = {
  [ADDRESS.kitchen]: { cycling: ADDRESS.cycling, library: ADDRESS.library },
  [ADDRESS.photos]: { weather: ADDRESS.weather },
};
const subnames: Record<string, Record<string, string>> = { [ADDRESS.fieldnote]: { docs: ADDRESS.docs } };
const granted = new Map<string, Capability[]>();
const followed = new Set(Object.keys(BOARDS));
const boards: Record<string, DemoPost[]> = structuredClone(BOARDS);
const hidden = new Set<string>();
let namesShared = false;
let scripts = true;
let encrypted = false;
let cache = 0.62 * GIB;
let lastCount: number | null = null;
let settings: Settings = {
  privacy: "padded",
  port: 4001,
  quota: "20GB",
  bootstrap: ["/dns4/one.nodes.example/tcp/4001/p2p/12D3KooWSmP4bdnGQ5vYzJcVtq7xKfR2hNaW8eTuLd3kXiB6oMyC"],
  mdns: true,
  upnp: true,
  torProxy: "127.0.0.1:9050",
};

const PEERS: NetworkStatus["peers"] = [
  ["Ro7dWk2uVbXyq9ZtHn4JcPfE5mLsGaT3vKiNh8BrDzYx", "/ip4/203.0.113.24/udp/4001/quic-v1"],
  ["Hq3nTz8fKpWcV6xYd2RmJb7sLuGe4aXoEi9NkChBvPtM", "/ip4/198.51.100.7/tcp/4001"],
  ["Bv9kLc4wQsXe7GhUj3TyNp6mZfRa2dKoWi8VtHxEnDbS", "/ip4/192.168.1.18/tcp/4001"],
  ["Tm5xJf8eNbYq2VcLd9WkGs4hRuPz7aKoXi3EtQvBnHyC", "/ip6/2001:db8:41::9/udp/4001/quic-v1"],
  ["Ky2pRw6tMgUh9XbEz4NcVj7sFdLa3qToHi8YkJxBnWvG", "/ip4/203.0.113.180/tcp/443"],
  ["Dn8sGv3yCkLe6WtPz9JbXm4hQuRa7fKoTi2VxNqHyEcB", "/ip4/198.51.100.92/udp/4001/quic-v1"],
  ["Zx4hEb7nUgTd3KcWy8RpLm6vJsFa9qXoNi5GtPkCzHwQ", "/ip4/203.0.113.51/tcp/4001"],
].map(([id, address]) => ({ id: `12D3KooW${id}`, address: address as string }));

const state = (): AppState => ({
  phase: "ready",
  error: null,
  address: ADDRESS.own,
  privacy: "padded",
  identityEncrypted: encrypted,
  version: pkg.version,
});

const nameOf = (address: string) => [...names].find(([, a]) => a === address)?.[0] ?? null;

function info(site: DemoSite): SiteInfo {
  const lang = detectLang();
  return {
    address: site.address,
    uri: `alter://${site.address}`,
    title: site.title[lang],
    description: site.description[lang],
    tags: site.tags[lang],
    contact: site.contact ?? null,
    encrypted: site.passphrase !== undefined,
    version: site.version,
    publishedAt: started - site.daysAgo * 86_400 - 5400,
  };
}

// ─── Addresses ──────────────────────────────────────────────────────────────

function resolve(text: string): { address: string; path: string; via: string | null } {
  const { host, path } = splitAddress(text);
  const labels = host.split(".");
  const root = labels.pop() ?? "";
  if (!isKey(root) && !NAME.test(root)) fail("invalid", `invalid address: ${text}`);
  let via: string | null = null;
  let address = isKey(root) ? root : names.get(root);
  if (!address) {
    via = [...trusted].find((person) => sharedNames[person]?.[root]) ?? null;
    address = via ? sharedNames[via]?.[root] : undefined;
  }
  if (!address) fail("unknown_name", `nobody you trust knows the name ${root}`);
  for (const label of labels.reverse()) {
    address = (address === ADDRESS.own ? zones.get(label) : subnames[address]?.[label]) ?? undefined;
    if (!address) fail("unknown_name", `the subname ${label} does not exist`);
  }
  return { address, path, via };
}

function known(address: string): DemoSite {
  return sites.get(resolve(address).address) ?? fail("not_found", "no provider answered within 20 s");
}

async function open(text: string, fresh: boolean): Promise<Opened> {
  const { address, path, via } = resolve(text);
  const first = !visited.has(address);
  await wait(first ? 900 : fresh ? 250 : 60);
  const site = sites.get(address);
  if (!site) fail("not_found", "no provider answered within 20 s");
  if (!site.pages[path]) fail("not_found", `the site has no page ${path}`);
  if (first) cache += site.bytes;
  visited.add(address);
  const open = site.passphrase === undefined || unlocked.has(address);
  return {
    site: info(site),
    path,
    name: nameOf(address),
    via: via ? { address: via, name: nameOf(via) } : null,
    pinned: pinned.has(address),
    own: address === ADDRESS.own,
    unlocked: open,
    frameUrl: open ? pageUrl(site, path, scripts, detectLang()) : "about:blank",
    isApp: open && site.app !== undefined,
  };
}

function publish(request: PublishRequest): Published {
  const old = sites.get(ADDRESS.own) as DemoSite;
  const text = (value: string) => ({ en: value, tr: value });
  const site: DemoSite = {
    ...old,
    title: request.title ? text(request.title) : old.title,
    description: text(request.description),
    tags: { en: request.tags, tr: request.tags },
    contact: request.contact ?? undefined,
    passphrase: request.passphrase ?? undefined,
    version: old.version + 1,
    daysAgo: -(now() - started) / 86_400 - 5400 / 86_400,
  };
  sites.set(ADDRESS.own, site);
  unlocked.add(ADDRESS.own);
  return { site: info(site), files: 14, bytes: site.bytes, announced: true };
}

// ─── App and boards ─────────────────────────────────────────────────────────

const TEXTS = {
  en: {
    description: "Counts words and sentences and lists the most frequent words.",
    result: (w: number, s: number, m: number) => `Words       ${w}\nSentences   ${s}\nReading     about ${m} min`,
    change: (n: number) => `Change      ${n >= 0 ? "+" : ""}${n} words since the last run`,
    top: "Most frequent",
    empty: "There is no text to count.",
  },
  tr: {
    description: "Sözcükleri ve cümleleri sayar, en sık geçen sözcükleri listeler.",
    result: (w: number, s: number, m: number) => `Sözcük      ${w}\nCümle       ${s}\nOkuma       yaklaşık ${m} dk`,
    change: (n: number) => `Değişim     son çalıştırmaya göre ${n >= 0 ? "+" : ""}${n} sözcük`,
    top: "En sık geçenler",
    empty: "Sayılacak metin yok.",
  },
};

function appInfo(address: string): AppView {
  const app = known(address).app ?? fail("app", "the site contains no app");
  return { ...app, description: TEXTS[detectLang()].description, granted: granted.get(address) ?? [] };
}

function runApp(address: string, input: string): AppRun {
  const allowed = appInfo(address).granted;
  const t = TEXTS[detectLang()];
  const list = input.toLocaleLowerCase(detectLang()).match(/\p{L}+/gu) ?? [];
  if (list.length === 0) return { status: 1, output: t.empty, log: [], fuelUsed: 1840 };
  const sentences = input.split(/[.!?]+/).filter((s) => s.trim()).length;
  const counts = new Map<string, number>();
  for (const word of list) counts.set(word, (counts.get(word) ?? 0) + 1);
  const top = [...counts].sort((a, b) => b[1] - a[1]).slice(0, 4);
  const lines = [t.result(list.length, sentences, Math.max(1, Math.round(list.length / 220)))];
  const log = [`input: ${input.length} characters`];
  if (allowed.includes("storage")) {
    if (lastCount !== null) lines.push(t.change(list.length - lastCount));
    lastCount = list.length;
    log.push("storage: last count saved");
  } else log.push("storage: not permitted, skipped");
  if (allowed.includes("clock")) log.push(`clock: ${new Date().toISOString().slice(0, 16)}Z`);
  lines.push("", t.top, ...top.map(([word, n]) => `  ${String(n).padStart(3)}  ${word}`));
  return { status: 0, output: lines.join("\n"), log, fuelUsed: 21_400 + input.length * 312 };
}

function boardPosts(name: string): PostView[] {
  const lang = detectLang();
  return (boards[name] ?? [])
    .filter((p) => !hidden.has(p.author))
    .map((p) => ({
      id: p.id,
      parent: p.parent,
      author: p.author,
      authorName: nameOf(p.author),
      own: p.author === ADDRESS.own,
      title: p.title?.[lang] ?? "",
      body: p.body[lang],
      createdAt: Math.floor(started - p.hoursAgo * 3600),
    }))
    .sort((a, b) => a.createdAt - b.createdAt);
}

function post(board: string, parent: string | null, title: string, body: string) {
  const id = `own-${Date.now()}`;
  const hoursAgo = -(now() - started) / 3600;
  (boards[board] ??= []).push({
    id, parent, author: ADDRESS.own, title: { en: title, tr: title }, body: { en: body, tr: body }, hoursAgo,
  });
  return { id, received: 5 };
}

const checkName = (name: string) => NAME.test(name) || fail("invalid", "names are 1-40 characters: a-z, 0-9, - and _");

const namesView = (): NamesView => ({
  names: [...names].map(([name, address]) => ({ name, address })).sort((a, b) => a.name.localeCompare(b.name)),
  trusted: [...trusted].map((address) => ({ address, name: nameOf(address) })),
  zones: [...zones].map(([name, address]) => ({ name, address })),
  shared: namesShared,
});

const pins = (): Pin[] =>
  [ADDRESS.own, ...pinned].flatMap((address) => {
    const site = sites.get(address);
    return site ? [{ site: info(site), blocks: site.blocks, own: address === ADDRESS.own }] : [];
  });

const network = (): NetworkStatus => ({
  peers: PEERS,
  listening: ["/ip4/192.168.1.40/tcp/4001", "/ip4/192.168.1.40/udp/4001/quic-v1"],
  external: ["/ip4/203.0.113.90/udp/4001/quic-v1"],
  dhtServer: true,
  used: cache + pins().reduce((sum, p) => sum + (sites.get(p.site.address)?.bytes ?? 0), 0) * 8,
  quota: 20 * GIB,
  pins: pinned.size,
});

function openExternal(url: string) {
  const target = url.startsWith("alterchat://") ? ALTERCHAT_DEMO + encodeURIComponent(url) : url;
  window.open(target, "_blank", "noopener,noreferrer");
}

// ─── Commands ───────────────────────────────────────────────────────────────

let pendingLink = new URLSearchParams(window.location.search).get("link");

// Arguments arrive untyped from the bridge; `lib/api.ts` is the only caller.
type Args = Record<string, any>;

const commands: Record<string, (args: Args) => unknown> = {
  app_state: state,
  start: state,
  set_identity_password: ({ password }) => void (encrypted = password !== null),
  network_status: network,
  connect_peer: async ({ address }) => {
    const id = /\/p2p\/(\w+)$/.exec(address)?.[1] ?? fail("invalid", "the address does not end with /p2p/ and a peer ID");
    await wait(500);
    return id;
  },
  open_address: ({ address, fresh }) => open(address, fresh),
  unlock_site: async ({ address, passphrase }) => {
    const site = known(address);
    await wait(350);
    if (site.passphrase !== passphrase) fail("wrong_passphrase", "decryption failed");
    unlocked.add(site.address);
  },
  set_scripts: ({ enabled }) => void (scripts = enabled),
  publish_site: async (request) => {
    await wait(1200);
    return publish(request as PublishRequest);
  },
  pick_path: ({ directory }) => (directory ? "/home/demo/sites/workshop-notes" : "/home/demo/sites/chair.html"),
  own_site: () => info(sites.get(ADDRESS.own) as DemoSite),
  list_pins: pins,
  pin_site: async ({ address }) => {
    await wait(300);
    pinned.add(known(address).address);
  },
  unpin_site: ({ address }) => void pinned.delete(address),
  download_site: async ({ address }) => {
    await wait(500);
    return `/home/demo/Downloads/${known(address).title.en.toLowerCase().replace(/\W+/g, "-")}`;
  },
  get_names: namesView,
  set_name: ({ name, address }) => {
    checkName(name);
    names.set(name, resolve(address).address);
  },
  remove_name: ({ name }) => void names.delete(name),
  set_trusted: ({ address, trusted: on }) => {
    const target = resolve(address).address;
    if (target === ADDRESS.own) fail("invalid", "this is your own address");
    if (on) trusted.add(target);
    else trusted.delete(target);
  },
  set_zone: ({ name, address }) => {
    checkName(name);
    zones.set(name, address === null ? null : resolve(address).address);
  },
  set_names_shared: ({ shared }) => void (namesShared = shared),
  search_tag: async ({ tag }) => {
    await wait(700);
    return [...sites.values()].filter((s) => s.tags[detectLang()].includes(tag)).map(info);
  },
  followed_boards: () => [...followed].sort(),
  follow_board: ({ name }) => {
    checkName(name);
    followed.add(name);
  },
  unfollow_board: ({ name }) => void followed.delete(name),
  load_board: async ({ name }) => {
    await wait(120);
    return boardPosts(name);
  },
  post_to_board: async ({ board, parent, title, body }) => {
    await wait(300);
    return post(board, parent, title, body);
  },
  hide_author: ({ address, hidden: on }) => void (on ? hidden.add(address) : hidden.delete(address)),
  app_info: ({ address }) => appInfo(address),
  set_app_permissions: ({ address, capabilities }) => void granted.set(address, capabilities),
  run_app: async ({ address, input }) => {
    await wait(350);
    return runApp(address, input);
  },
  get_settings: () => settings,
  save_settings: ({ settings: next }) => {
    if (next.quota && !/^\d+(\.\d+)?\s*([KMGT]i?B)?$/i.test(next.quota)) fail("invalid", `invalid size ${next.quota} (example: 20GB)`);
    settings = next;
  },
  clear_history: () => {
    const freed = cache;
    cache = 0;
    visited.clear();
    pinned.forEach((address) => visited.add(address));
    return freed;
  },
  open_external: ({ url }) => openExternal(url),
  take_pending_link: () => {
    const link = pendingLink?.startsWith("alter://") ? pendingLink : null;
    pendingLink = null;
    return link;
  },
  "plugin:updater|check": () => null,
  "plugin:process|restart": () => window.location.reload(),
};

export function install() {
  if (readStored("bookmarks") === null) {
    const lang = detectLang();
    const marks = [
      [ADDRESS.kitchen, "/lentil-soup"],
      [ADDRESS.photos, "/"],
      [ADDRESS.library, "/events"],
      [ADDRESS.words, "/"],
      [ADDRESS.family, "/"],
    ].map(([address, path]) => {
      const site = sites.get(address as string) as DemoSite;
      return { address, path, title: site.passphrase ? site.title[lang] : site.pages[path as string]?.title[lang] };
    });
    writeStored("bookmarks", JSON.stringify(marks));
  }
  mockIPC(
    async (command, args) => {
      const run = commands[command] ?? fail("invalid", `unknown command ${command}`);
      return run((args ?? {}) as Args);
    },
    { shouldMockEvents: true },
  );
}
