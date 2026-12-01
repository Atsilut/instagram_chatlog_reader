// SPDX-License-Identifier: AGPL-3.0-or-later

import { useEffect, useState } from "react";

export interface StatsSettings {
  /** A silence longer than this many minutes starts a new conversation session. */
  sessionGapMin: number;
  /** Show per-person counts per 1,000 of that person's messages instead of raw counts. */
  perThousand: boolean;
}

export const SESSION_GAP_MIN = 1;
export const SESSION_GAP_MAX = 1440;
const DEFAULT_SESSION_GAP = 30;

const GAP_KEY = "icv-stats-session-gap";
const PER_THOUSAND_KEY = "icv-stats-per-thousand";

export function clampSessionGap(minutes: number): number {
  if (!Number.isFinite(minutes)) return DEFAULT_SESSION_GAP;
  return Math.min(SESSION_GAP_MAX, Math.max(SESSION_GAP_MIN, Math.round(minutes)));
}

function load(): StatsSettings {
  const gap = localStorage.getItem(GAP_KEY);
  return {
    sessionGapMin: gap === null ? DEFAULT_SESSION_GAP : clampSessionGap(Number(gap)),
    perThousand: localStorage.getItem(PER_THOUSAND_KEY) === "1",
  };
}

let current = load();
const listeners = new Set<() => void>();

export function getStatsSettings(): StatsSettings {
  return current;
}

export function setStatsSettings(patch: Partial<StatsSettings>) {
  current = { ...current, ...patch, sessionGapMin: clampSessionGap(patch.sessionGapMin ?? current.sessionGapMin) };
  localStorage.setItem(GAP_KEY, String(current.sessionGapMin));
  localStorage.setItem(PER_THOUSAND_KEY, current.perThousand ? "1" : "0");
  listeners.forEach((listener) => listener());
}

/** Re-renders the component when a statistics setting changes. */
export function useStatsSettings(): StatsSettings {
  const [, redraw] = useState(0);
  useEffect(() => {
    const listener = () => redraw((n) => n + 1);
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  }, []);
  return current;
}
