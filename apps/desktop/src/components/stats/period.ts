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
