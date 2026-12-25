/** Helpers for `alter://` addresses. The backend does the real validation. */

export const SCHEME = "alter://";
const KEY = /^[a-z2-7]{56}$/;
export const NAME = /^[a-z0-9_-]{1,40}$/;

export function isKey(host: string): boolean {
  return KEY.test(host);
}

/** Splits what a person typed into host and percent-encoded path. */
export function splitAddress(text: string): { host: string; path: string } {
  const rest = text.trim().replace(/^alter:\/*/i, "");
  const end = rest.search(/[/?#]/);
  const host = (end < 0 ? rest : rest.slice(0, end)).toLowerCase();
  const path = end < 0 ? "" : (rest.slice(end).split(/[?#]/)[0] ?? "");
  return { host, path: encodePath(path) };
}

export function decodePath(path: string): string {
  try {
    return decodeURIComponent(path);
  } catch {
    return path;
  }
}

/** Encodes a path once, whether or not it is encoded already. */
export function encodePath(path: string): string {
  const encoded = decodePath(path).split("/").map(encodeURIComponent).join("/");
  if (encoded === "" || encoded === "/") return "/";
  return encoded.startsWith("/") ? encoded : `/${encoded}`;
}

export function joinAddress(host: string, path: string): string {
  return SCHEME + host + (path === "/" ? "" : path);
}

export function shortKey(address: string): string {
  const host = address.replace(SCHEME, "");
  return host.length > 20 ? `${host.slice(0, 8)}…${host.slice(-6)}` : host;
}

/** The host as shown to people: names in full, a key shortened. */
export function hostLabel(host: string): string {
  return host.replace(/[a-z2-7]{56}$/, shortKey);
}

export function isContact(text: string): boolean {
  return (
    text.length <= 2048 &&
    text.startsWith("alterchat://connect?") &&
    /^[\x21-\x7e]+$/.test(text) &&
    !/["'<>`\\]/.test(text)
  );
}

/** Splits comma or space separated tags and normalises them like the backend. */
export function parseTags(text: string): { tags: string[]; invalid: string[] } {
  const tags = new Set<string>();
  const invalid: string[] = [];
  for (const raw of text.split(/[\s,]+/)) {
    const tag = raw.replace(/^#+/, "").toLowerCase();
    if (!tag) continue;
    if (/^[\p{Alphabetic}\p{N}-]+$/u.test(tag) && new TextEncoder().encode(tag).length <= 64) tags.add(tag);
    else invalid.push(raw);
  }
  return { tags: [...tags], invalid };
}

const MAX_SHARED_CHARS = 2000;

/** Link that asks AlterChat to place a title and an address in a message. */
export function shareLink(title: string, uri: string): string {
  const clean = title.replace(/\p{C}/gu, " ").replace(/\s+/g, " ").trim();
  const room = MAX_SHARED_CHARS - uri.length - 1;
  const head = [...clean].slice(0, Math.max(0, room)).join("");
  return `alterchat://share?text=${encodeURIComponent(head ? `${head}\n${uri}` : uri)}`;
}
