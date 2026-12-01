// SPDX-License-Identifier: AGPL-3.0-or-later

import { useEffect, useState } from "react";

export interface StatsSettings {
  /** A silence longer than this many minutes starts a new conversation session. */
  sessionGapMin: number;
  /** Show per-person counts per 1,000 of that person's messages instead of raw counts. */
  perThousand: boolean;
  /** Words left out of word rankings on top of the built-in stop words. */
  extraStopWords: string[];
  /** Built-in stop words that should be counted after all. */
  removedStopWords: string[];
}

export const SESSION_GAP_MIN = 1;
export const SESSION_GAP_MAX = 1440;
const DEFAULT_SESSION_GAP = 30;

const GAP_KEY = "icv-stats-session-gap";
const PER_THOUSAND_KEY = "icv-stats-per-thousand";
const EXTRA_STOP_KEY = "icv-stats-stop-words-extra";
const REMOVED_STOP_KEY = "icv-stats-stop-words-removed";

export function clampSessionGap(minutes: number): number {
  if (!Number.isFinite(minutes)) return DEFAULT_SESSION_GAP;
  return Math.min(SESSION_GAP_MAX, Math.max(SESSION_GAP_MIN, Math.round(minutes)));
}

/** Trimmed, lowercased words without blanks or repeats. */
export function cleanWords(words: unknown): string[] {
  if (!Array.isArray(words)) return [];
  const out: string[] = [];
  for (const w of words) {
    if (typeof w !== "string") continue;
    const word = w.trim().toLowerCase();
    if (word && !out.includes(word)) out.push(word);
  }
  return out;
}

function loadWords(key: string): string[] {
  try {
    return cleanWords(JSON.parse(localStorage.getItem(key) ?? "[]"));
  } catch {
    return [];
  }
}

function load(): StatsSettings {
  const gap = localStorage.getItem(GAP_KEY);
  return {
    sessionGapMin: gap === null ? DEFAULT_SESSION_GAP : clampSessionGap(Number(gap)),
    perThousand: localStorage.getItem(PER_THOUSAND_KEY) === "1",
    extraStopWords: loadWords(EXTRA_STOP_KEY),
    removedStopWords: loadWords(REMOVED_STOP_KEY),
  };
}

let current = load();
const listeners = new Set<() => void>();

export function getStatsSettings(): StatsSettings {
  return current;
}

export function setStatsSettings(patch: Partial<StatsSettings>) {
  current = {
    ...current,
    ...patch,
    sessionGapMin: clampSessionGap(patch.sessionGapMin ?? current.sessionGapMin),
    extraStopWords: cleanWords(patch.extraStopWords ?? current.extraStopWords),
    removedStopWords: cleanWords(patch.removedStopWords ?? current.removedStopWords),
  };
  localStorage.setItem(GAP_KEY, String(current.sessionGapMin));
  localStorage.setItem(PER_THOUSAND_KEY, current.perThousand ? "1" : "0");
  localStorage.setItem(EXTRA_STOP_KEY, JSON.stringify(current.extraStopWords));
  localStorage.setItem(REMOVED_STOP_KEY, JSON.stringify(current.removedStopWords));
  listeners.forEach((listener) => listener());
}

/** Leaves `word` out of word rankings from now on. */
export function hideWord(word: string) {
  const w = word.trim().toLowerCase();
  setStatsSettings({
    extraStopWords: [...current.extraStopWords, w],
    removedStopWords: current.removedStopWords.filter((x) => x !== w),
  });
}

/** Counts `word` even when it is a built-in stop word. */
export function alwaysCountWord(word: string) {
  const w = word.trim().toLowerCase();
  setStatsSettings({
    removedStopWords: [...current.removedStopWords, w],
    extraStopWords: current.extraStopWords.filter((x) => x !== w),
  });
}

/** Undoes `hideWord` or `alwaysCountWord` for `word`. */
export function resetWord(word: string) {
  setStatsSettings({
    extraStopWords: current.extraStopWords.filter((x) => x !== word),
    removedStopWords: current.removedStopWords.filter((x) => x !== word),
  });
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
