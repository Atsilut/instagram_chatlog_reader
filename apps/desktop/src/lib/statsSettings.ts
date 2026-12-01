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
  /** A reply later than this many minutes is not counted as a response. */
  responseMaxMin: number;
  /** Message kinds left out of reply pairing. */
  responseExcludeKinds: ReplyKind[];
}

export const SESSION_GAP_MIN = 1;
export const SESSION_GAP_MAX = 1440;
const DEFAULT_SESSION_GAP = 30;
export const RESPONSE_MAX_MIN = 1;
export const RESPONSE_MAX_MAX = 10080;
const DEFAULT_RESPONSE_MAX = 360;

/** Message kinds that can be left out of reply pairing, as the backend names them. */
export const REPLY_KINDS = ["like", "media", "share", "link"] as const;
export type ReplyKind = (typeof REPLY_KINDS)[number];

const GAP_KEY = "icv-stats-session-gap";
const PER_THOUSAND_KEY = "icv-stats-per-thousand";
const EXTRA_STOP_KEY = "icv-stats-stop-words-extra";
const REMOVED_STOP_KEY = "icv-stats-stop-words-removed";
const RESPONSE_MAX_KEY = "icv-stats-response-max";
const RESPONSE_EXCLUDE_KEY = "icv-stats-response-exclude";

function clamp(minutes: number, min: number, max: number, fallback: number): number {
  if (!Number.isFinite(minutes)) return fallback;
  return Math.min(max, Math.max(min, Math.round(minutes)));
}

export function clampSessionGap(minutes: number): number {
  return clamp(minutes, SESSION_GAP_MIN, SESSION_GAP_MAX, DEFAULT_SESSION_GAP);
}

export function clampResponseMax(minutes: number): number {
  return clamp(minutes, RESPONSE_MAX_MIN, RESPONSE_MAX_MAX, DEFAULT_RESPONSE_MAX);
}

/** Known reply kinds without repeats, in `REPLY_KINDS` order. */
export function cleanKinds(kinds: unknown): ReplyKind[] {
  if (!Array.isArray(kinds)) return [];
  return REPLY_KINDS.filter((k) => kinds.includes(k));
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

function loadJson(key: string): unknown {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "[]");
  } catch {
    return [];
  }
}

function load(): StatsSettings {
  const gap = localStorage.getItem(GAP_KEY);
  const responseMax = localStorage.getItem(RESPONSE_MAX_KEY);
  return {
    sessionGapMin: gap === null ? DEFAULT_SESSION_GAP : clampSessionGap(Number(gap)),
    perThousand: localStorage.getItem(PER_THOUSAND_KEY) === "1",
    extraStopWords: cleanWords(loadJson(EXTRA_STOP_KEY)),
    removedStopWords: cleanWords(loadJson(REMOVED_STOP_KEY)),
    responseMaxMin: responseMax === null ? DEFAULT_RESPONSE_MAX : clampResponseMax(Number(responseMax)),
    responseExcludeKinds: cleanKinds(loadJson(RESPONSE_EXCLUDE_KEY)),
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
    responseMaxMin: clampResponseMax(patch.responseMaxMin ?? current.responseMaxMin),
    responseExcludeKinds: cleanKinds(patch.responseExcludeKinds ?? current.responseExcludeKinds),
  };
  localStorage.setItem(GAP_KEY, String(current.sessionGapMin));
  localStorage.setItem(PER_THOUSAND_KEY, current.perThousand ? "1" : "0");
  localStorage.setItem(EXTRA_STOP_KEY, JSON.stringify(current.extraStopWords));
  localStorage.setItem(REMOVED_STOP_KEY, JSON.stringify(current.removedStopWords));
  localStorage.setItem(RESPONSE_MAX_KEY, String(current.responseMaxMin));
  localStorage.setItem(RESPONSE_EXCLUDE_KEY, JSON.stringify(current.responseExcludeKinds));
  listeners.forEach((listener) => listener());
}

/** Leaves messages of `kind` out of reply pairing, or counts them again. */
export function setReplyKindExcluded(kind: ReplyKind, excluded: boolean) {
  const others = current.responseExcludeKinds.filter((k) => k !== kind);
  setStatsSettings({ responseExcludeKinds: excluded ? [...others, kind] : others });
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
