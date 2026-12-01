// SPDX-License-Identifier: AGPL-3.0-or-later

import { useEffect, useState } from "react";

/** Results already loaded in this statistics view, by request key. */
export type StatsCache = Map<string, unknown>;

export interface StatsResult<T> {
  /** The result for `key`, or the previous result while it loads. */
  data: T | null;
  loading: boolean;
  error: string | null;
}

/**
 * Loads a statistics result once per `key` (the command plus its filter and options).
 * A response that arrives after the key changed is dropped. Cached results come back
 * at once, so switching tabs does not ask the backend again.
 */
export function useStats<T>(cache: StatsCache, key: string, load: () => Promise<T>): StatsResult<T> {
  const [state, setState] = useState<{ key: string; data: T | null; error: string | null }>({ key: "", data: null, error: null });

  useEffect(() => {
    if (cache.has(key)) return;
    let alive = true;
    load().then(
      (data) => {
        if (!alive) return;
        cache.set(key, data);
        setState({ key, data, error: null });
      },
      (e) => alive && setState((s) => ({ key, data: s.data, error: String(e) })),
    );
    return () => {
      alive = false;
    };
    // `load` is rebuilt every render; `key` already identifies the request.
  }, [cache, key]);

  if (cache.has(key)) return { data: cache.get(key) as T, loading: false, error: null };
  const error = state.key === key ? state.error : null;
  return { data: state.data, loading: error === null, error };
}

/** A stable key for one request. */
export function statsKey(command: string, ...args: unknown[]): string {
  return JSON.stringify([command, ...args]);
}
