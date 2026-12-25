import { useSyncExternalStore } from "react";
import { encodePath, isKey } from "./address";
import { readStored, writeStored } from "./storage";

export interface Bookmark {
  address: string;
  path: string;
  title: string;
}

function load(): Bookmark[] {
  try {
    const saved: unknown = JSON.parse(readStored("bookmarks") ?? "[]");
    if (!Array.isArray(saved)) return [];
    return saved.flatMap((b: Partial<Bookmark> | null) =>
      b && typeof b.address === "string" && isKey(b.address)
        ? [{ address: b.address, path: encodePath(String(b.path ?? "/")), title: String(b.title ?? "") }]
        : [],
    );
  } catch {
    return [];
  }
}

let cached: Bookmark[] | null = null;
const current = () => (cached ??= load());
const listeners = new Set<() => void>();

function commit(next: Bookmark[]) {
  cached = next;
  writeStored("bookmarks", JSON.stringify(next));
  listeners.forEach((notify) => notify());
}

const same = (a: Bookmark, address: string, path: string) => a.address === address && a.path === path;

export function useBookmarks(): Bookmark[] {
  return useSyncExternalStore(
    (notify) => {
      listeners.add(notify);
      return () => listeners.delete(notify);
    },
    current,
  );
}

/** Adds the page or removes it if it is bookmarked already. Returns whether it now is. */
export function toggleBookmark(entry: Bookmark): boolean {
  const bookmarks = current();
  const exists = bookmarks.some((b) => same(b, entry.address, entry.path));
  commit(
    exists
      ? bookmarks.filter((b) => !same(b, entry.address, entry.path))
      : [...bookmarks, entry],
  );
  return !exists;
}
