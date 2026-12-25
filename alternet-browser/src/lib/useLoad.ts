import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { toApiError, type ApiError } from "./api";

export interface Loaded<T> {
  data: T | null;
  error: ApiError | null;
  loading: boolean;
  reload: () => Promise<void>;
}

/** Loads data when `key` changes and drops answers that arrive too late. */
export function useLoad<T>(load: () => Promise<T>, key: unknown = null): Loaded<T> {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<ApiError | null>(null);
  const [loading, setLoading] = useState(true);
  const latest = useRef(load);
  latest.current = load;
  const run = useRef(0);

  const reload = useCallback(async () => {
    const current = ++run.current;
    setLoading(true);
    try {
      const result = await latest.current();
      if (current !== run.current) return;
      setData(result);
      setError(null);
    } catch (e) {
      if (current === run.current) setError(toApiError(e));
    } finally {
      if (current === run.current) setLoading(false);
    }
  }, []);

  useEffect(() => {
    setData(null);
    void reload();
    return () => {
      run.current += 1;
    };
  }, [key, reload]);

  return { data, error, loading, reload };
}

/** Whether the tab around a component is the one on screen. */
export const TabVisible = createContext(true);

/**
 * Reloads data of this device when its tab is shown again, because other tabs
 * may have changed it in the meantime.
 */
export function useRefreshOnShow(...lists: Pick<Loaded<unknown>, "reload">[]) {
  const visible = useContext(TabVisible);
  const wasVisible = useRef(visible);
  const latest = useRef(lists);
  latest.current = lists;
  useEffect(() => {
    if (visible && !wasVisible.current) latest.current.forEach((list) => void list.reload());
    wasVisible.current = visible;
  }, [visible]);
}
