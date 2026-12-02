// SPDX-License-Identifier: AGPL-3.0-or-later

import { civilDate, zonedMinute } from "../../lib/format";

/** The time span statistics cover. Months are 0-11; range dates are `YYYY-MM-DD` or empty. */
export type Period =
  | { kind: "all" }
  | { kind: "year"; year: number }
  | { kind: "month"; year: number; month: number }
  | { kind: "range"; from: string; to: string };

// Period bounds are the selected timezone's calendar, stored as UTC minutes.
const minuteAt = (year: number, month: number, day = 1) => zonedMinute(year, month, day);

function isoMinute(iso: string): number | null {
  const [y, m, d] = iso.split("-").map(Number);
  return y && m && d ? minuteAt(y, m - 1, d) : null;
}

function endOfDay(iso: string): number | null {
  const [y, m, d] = iso.split("-").map(Number);
  return y && m && d ? zonedMinute(y, m - 1, d, 23, 59) : null;
}

function yearNow(): number {
  return civilDate(Math.floor(Date.now() / 60_000)).year;
}

/** Inclusive minute bounds in the selected timezone; `null` means unbounded. */
export function periodRange(p: Period): { fromMinute: number | null; toMinute: number | null } {
  switch (p.kind) {
    case "all":
      return { fromMinute: null, toMinute: null };
    case "year":
      return { fromMinute: minuteAt(p.year, 0), toMinute: minuteAt(p.year + 1, 0) - 1 };
    case "month":
      return { fromMinute: minuteAt(p.year, p.month), toMinute: minuteAt(p.year, p.month + 1) - 1 };
    case "range":
      return { fromMinute: isoMinute(p.from), toMinute: endOfDay(p.to) };
  }
}

/** Calendar years from the first to the last message, newest first. */
export function yearsBetween(firstMinute: number, lastMinute: number): number[] {
  const first = civilDate(firstMinute).year;
  const last = civilDate(lastMinute).year;
  return Array.from({ length: last - first + 1 }, (_, i) => last - i);
}

/** `YYYY-MM-DD` of a minute in the selected timezone. */
export function minuteIso(minute: number): string {
  const { year, month, day } = civilDate(minute);
  return `${year}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

/** A short label for a period choice. */
export function periodLabel(p: Period): string {
  switch (p.kind) {
    case "all":
      return "All time";
    case "year":
      return String(p.year);
    case "month": {
      const date = new Date(Date.UTC(p.year, p.month, 1));
      return new Intl.DateTimeFormat(undefined, { month: "short", year: "numeric", timeZone: "UTC" }).format(date);
    }
    case "range":
      return p.from && p.to ? `${p.from} – ${p.to}` : p.from || p.to || "Custom";
  }
}

/**
 * The same-length period just before `p`. For "all time" there is no natural pair,
 * so the previous calendar year is suggested when bounds are known.
 */
export function periodBefore(p: Period, bounds: { firstMinute: number; lastMinute: number } | null): Period {
  switch (p.kind) {
    case "year":
      return { kind: "year", year: p.year - 1 };
    case "month": {
      const month = p.month === 0 ? 11 : p.month - 1;
      const year = p.month === 0 ? p.year - 1 : p.year;
      return { kind: "month", year, month };
    }
    case "range": {
      const from = isoMinute(p.from);
      const to = isoMinute(p.to);
      if (from === null || to === null) {
        return { kind: "year", year: (bounds ? civilDate(bounds.lastMinute).year : yearNow()) - 1 };
      }
      const length = to - from + 1;
      const prevTo = from - 1;
      const prevFrom = prevTo - length + 1;
      return { kind: "range", from: minuteIso(prevFrom), to: minuteIso(prevTo) };
    }
    case "all":
      return { kind: "year", year: (bounds ? civilDate(bounds.lastMinute).year : yearNow()) - 1 };
  }
}
