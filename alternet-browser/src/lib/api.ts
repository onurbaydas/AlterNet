import { invoke } from "@tauri-apps/api/core";

export type Privacy = "clear" | "padded" | "onion" | "tor";
export type Capability = "clock" | "storage" | "network";

export interface AppState {
  phase: "locked" | "starting" | "ready" | "failed";
  error: string | null;
  address: string | null;
  privacy: Privacy;
  identityEncrypted: boolean;
  version: string;
}

export interface SiteInfo {
  address: string;
  uri: string;
  title: string;
  description: string;
  tags: string[];
  contact: string | null;
  encrypted: boolean;
  version: number;
  /** Unix time in seconds. */
  publishedAt: number;
}

export interface Opened {
  site: SiteInfo;
  path: string;
  name: string | null;
  via: { address: string; name: string | null } | null;
  pinned: boolean;
  own: boolean;
  unlocked: boolean;
  frameUrl: string;
  isApp: boolean;
}

export interface NetworkStatus {
  peers: { id: string; address: string }[];
  listening: string[];
  external: string[];
  dhtServer: boolean;
  used: number;
  quota: number;
  pins: number;
}

export interface PostView {
  id: string;
  parent: string | null;
  author: string;
  authorName: string | null;
  own: boolean;
  title: string;
  body: string;
  createdAt: number;
}

export interface AppView {
  name: string;
  version: string;
  description: string;
  capabilities: Capability[];
  granted: Capability[];
}

export interface NamesView {
  names: { name: string; address: string }[];
  trusted: { address: string; name: string | null }[];
  zones: { name: string; address: string | null }[];
  shared: boolean;
}

export interface Settings {
  privacy: Privacy;
  port: number;
  quota: string;
  bootstrap: string[];
  mdns: boolean;
  upnp: boolean;
  torProxy: string;
}

export interface Published {
  site: SiteInfo;
  files: number;
  bytes: number;
  announced: boolean;
}

export interface Pin {
  site: SiteInfo;
  blocks: number;
  own: boolean;
}

export interface AppRun {
  status: number;
  output: string;
  log: string[];
  fuelUsed: number;
}

export const ERROR_CODES = [
  "not_found",
  "unknown_name",
  "passphrase_required",
  "wrong_passphrase",
  "quota",
  "network",
  "invalid",
  "app",
  "in_use",
  "io",
  "not_ready",
] as const;
export type ErrorCode = (typeof ERROR_CODES)[number];

export interface ApiError {
  code: ErrorCode;
  message: string;
}

export function toApiError(error: unknown): ApiError {
  if (typeof error === "object" && error !== null && "code" in error) {
    const { code, message } = error as { code: unknown; message?: unknown };
    const known = ERROR_CODES.find((c) => c === code);
    return { code: known ?? "io", message: String(message ?? code) };
  }
  return { code: "io", message: error instanceof Error ? error.message : String(error) };
}

export interface PublishRequest {
  path: string;
  title: string;
  description: string;
  tags: string[];
  contact: string | null;
  passphrase: string | null;
}

export const api = {
  appState: () => invoke<AppState>("app_state"),
  start: (password: string | null) => invoke<AppState>("start", { password }),
  setIdentityPassword: (password: string | null) =>
    invoke<void>("set_identity_password", { password }),
  networkStatus: () => invoke<NetworkStatus>("network_status"),
  connectPeer: (address: string) => invoke<string>("connect_peer", { address }),
  openAddress: (address: string, fresh: boolean) =>
    invoke<Opened>("open_address", { address, fresh }),
  unlockSite: (address: string, passphrase: string) =>
    invoke<void>("unlock_site", { address, passphrase }),
  setScripts: (enabled: boolean) => invoke<void>("set_scripts", { enabled }),
  publishSite: (request: PublishRequest) =>
    invoke<Published>("publish_site", { ...request }),
  pickPath: (directory: boolean) => invoke<string | null>("pick_path", { directory }),
  ownSite: () => invoke<SiteInfo | null>("own_site"),
  listPins: () => invoke<Pin[]>("list_pins"),
  pinSite: (address: string) => invoke<void>("pin_site", { address }),
  unpinSite: (address: string) => invoke<void>("unpin_site", { address }),
  downloadSite: (address: string) => invoke<string | null>("download_site", { address }),
  getNames: () => invoke<NamesView>("get_names"),
  setName: (name: string, address: string) => invoke<void>("set_name", { name, address }),
  removeName: (name: string) => invoke<void>("remove_name", { name }),
  setTrusted: (address: string, trusted: boolean) =>
    invoke<void>("set_trusted", { address, trusted }),
  setZone: (name: string, address: string | null) =>
    invoke<void>("set_zone", { name, address }),
  setNamesShared: (shared: boolean) => invoke<void>("set_names_shared", { shared }),
  searchTag: (tag: string) => invoke<SiteInfo[]>("search_tag", { tag }),
  followedBoards: () => invoke<string[]>("followed_boards"),
  followBoard: (name: string) => invoke<void>("follow_board", { name }),
  unfollowBoard: (name: string) => invoke<void>("unfollow_board", { name }),
  loadBoard: (name: string) => invoke<PostView[]>("load_board", { name }),
  postToBoard: (board: string, parent: string | null, title: string, body: string) =>
    invoke<{ id: string; received: number }>("post_to_board", { board, parent, title, body }),
  hideAuthor: (address: string, hidden: boolean) =>
    invoke<void>("hide_author", { address, hidden }),
  appInfo: (address: string) => invoke<AppView>("app_info", { address }),
  setAppPermissions: (address: string, capabilities: Capability[]) =>
    invoke<void>("set_app_permissions", { address, capabilities }),
  runApp: (address: string, input: string) => invoke<AppRun>("run_app", { address, input }),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  clearHistory: () => invoke<number>("clear_history"),
  openExternal: (url: string) => invoke<void>("open_external", { url }),
  takePendingLink: () => invoke<string | null>("take_pending_link"),
};
