// SPDX-License-Identifier: AGPL-3.0-or-later

/** The time span statistics cover. Months are 0-11; range dates are `YYYY-MM-DD` or empty. */
export type Period =
  | { kind: "all" }
  | { kind: "year"; year: number }
  | { kind: "month"; year: number; month: number }
  | { kind: "range"; from: string; to: string };

const MS_PER_MINUTE = 60_000;

// Message times are wall-clock minutes stored as if UTC, so periods are built in UTC too.
const minuteAt = (year: number, month: number, day = 1) => Date.UTC(year, month, day) / MS_PER_MINUTE;

function isoMinute(iso: string): number | null {
  const [y, m, d] = iso.split("-").map(Number);
  return y && m && d ? minuteAt(y, m - 1, d) : null;
}

/** Inclusive wall-clock minute bounds; `null` means unbounded. */
export function periodRange(p: Period): { fromMinute: number | null; toMinute: number | null } {
  switch (p.kind) {
    case "all":
      return { fromMinute: null, toMinute: null };
    case "year":
      return { fromMinute: minuteAt(p.year, 0), toMinute: minuteAt(p.year + 1, 0) - 1 };
    case "month":
      return { fromMinute: minuteAt(p.year, p.month), toMinute: minuteAt(p.year, p.month + 1) - 1 };
    case "range": {
      const from = isoMinute(p.from);
      const to = isoMinute(p.to);
      return { fromMinute: from, toMinute: to === null ? null : to + 1439 };
    }
  }
}

/** Calendar years from the first to the last message, newest first. */
export function yearsBetween(firstMinute: number, lastMinute: number): number[] {
  const first = new Date(firstMinute * MS_PER_MINUTE).getUTCFullYear();
  const last = new Date(lastMinute * MS_PER_MINUTE).getUTCFullYear();
  return Array.from({ length: last - first + 1 }, (_, i) => last - i);
}

/** `YYYY-MM-DD` of a wall-clock minute. */
export function minuteIso(minute: number): string {
  return new Date(minute * MS_PER_MINUTE).toISOString().slice(0, 10);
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
        return bounds ? { kind: "year", year: new Date(bounds.lastMinute * MS_PER_MINUTE).getUTCFullYear() - 1 } : { kind: "year", year: new Date().getUTCFullYear() - 1 };
      }
      const length = to - from + 1;
      const prevTo = from - 1;
      const prevFrom = prevTo - length + 1;
      return { kind: "range", from: minuteIso(prevFrom), to: minuteIso(prevTo) };
    }
    case "all": {
      const year = bounds
        ? new Date(bounds.lastMinute * MS_PER_MINUTE).getUTCFullYear() - 1
        : new Date().getUTCFullYear() - 1;
      return { kind: "year", year };
    }
  }
}
