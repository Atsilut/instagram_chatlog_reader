// SPDX-License-Identifier: AGPL-3.0-or-later

import { useMemo, useState } from "react";
import { LEVEL_SWATCHES, LEVELS } from "./Heatmap";
import { useWidth } from "./useWidth";

interface Props {
  /** Active days (days since 1970-01-01) with their message counts. */
  days: { day: number; total: number }[];
  /** First weekday of a column, Sunday = 0. */
  weekStart: number;
  /** Seven short weekday names in display order. */
  weekdayLabels: string[];
  monthLabel: (monthIndex: number) => string;
  dayLabel: (day: number) => string;
  /** Extra text for a day, such as its first and last message time. */
  dayDetail?: (day: number) => string | undefined;
  onSelect?: (day: number) => void;
}

const LEFT = 30;
const TOP = 16;
const GAP = 2;
const MS_PER_DAY = 86_400_000;

const yearOf = (day: number) => new Date(day * MS_PER_DAY).getUTCFullYear();
const firstDayOf = (year: number, month = 0) => Date.UTC(year, month, 1) / MS_PER_DAY;
const weekdayOf = (day: number) => (((day + 4) % 7) + 7) % 7;

/** One year of days as weekly columns; darker cells had more messages. */
export function CalendarHeatmap({ days, weekStart, weekdayLabels, monthLabel, dayLabel, dayDetail, onSelect }: Props) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const years = useMemo(() => [...new Set(days.map((d) => yearOf(d.day)))].sort((a, b) => a - b), [days]);
  const [picked, setPicked] = useState<number | null>(null);
  const [hover, setHover] = useState<number | null>(null);
  const year = picked !== null && years.includes(picked) ? picked : (years[years.length - 1] ?? new Date().getUTCFullYear());
  const counts = useMemo(() => new Map(days.map((d) => [d.day, d.total])), [days]);
  // Levels come from the whole range so colours mean the same in every year.
  const cuts = useMemo(() => {
    const sorted = days.map((d) => d.total).sort((a, b) => a - b);
    const q = (p: number) => sorted[Math.floor(p * (sorted.length - 1))] ?? 0;
    return [q(0.25), q(0.5), q(0.75)];
  }, [days]);

  const start = firstDayOf(year);
  const end = firstDayOf(year + 1) - 1;
  const lead = (weekdayOf(start) - weekStart + 7) % 7;
  const column = (day: number) => Math.floor((day - start + lead) / 7);
  const row = (day: number) => (weekdayOf(day) - weekStart + 7) % 7;
  const weeks = column(end) + 1;
  const cell = Math.max(4, Math.min(14, (width - LEFT) / weeks - GAP));
  const height = TOP + 7 * (cell + GAP);
  const level = (v: number) => (v === 0 ? 0 : v <= cuts[0] ? 1 : v <= cuts[1] ? 2 : v <= cuts[2] ? 3 : 4);
  const yearTotal = days.filter((d) => d.day >= start && d.day <= end).reduce((sum, d) => sum + d.total, 0);
  const at = years.indexOf(year);

  const cells = [];
  for (let day = start; day <= end; day++) {
    const v = counts.get(day) ?? 0;
    cells.push(
      <rect
        key={day}
        x={LEFT + column(day) * (cell + GAP)}
        y={TOP + row(day) * (cell + GAP)}
        width={cell}
        height={cell}
        rx={2}
        className={`${LEVELS[level(v)]} ${onSelect && v > 0 ? "cursor-pointer" : ""}`}
        onMouseEnter={() => setHover(day)}
        onMouseLeave={() => setHover((h) => (h === day ? null : h))}
        onClick={onSelect && v > 0 ? () => onSelect(day) : undefined}
      >
        <title>{`${dayLabel(day)}: ${v.toLocaleString()}${dayDetail?.(day) ? ` · ${dayDetail(day)}` : ""}`}</title>
      </rect>,
    );
  }

  return (
    <div ref={ref} className="w-full">
      <div className="mb-2 flex items-center gap-2 text-xs text-zinc-500">
        <YearStep label="Previous year" disabled={at <= 0} onClick={() => setPicked(years[at - 1])}>
          ‹
        </YearStep>
        <span className="font-semibold text-zinc-800 tabular-nums dark:text-zinc-100">{year}</span>
        <YearStep label="Next year" disabled={at < 0 || at >= years.length - 1} onClick={() => setPicked(years[at + 1])}>
          ›
        </YearStep>
        <span>{yearTotal.toLocaleString()} messages</span>
      </div>
      {width > 0 && (
        <svg width={width} height={height} className="block">
          {Array.from({ length: 12 }, (_, m) => (
            <text key={m} x={LEFT + column(firstDayOf(year, m)) * (cell + GAP)} y={10} className="fill-zinc-500 text-[10px]">
              {monthLabel(year * 12 + m)}
            </text>
          ))}
          {[1, 3, 5].map((r) => (
            <text key={r} x={LEFT - 6} y={TOP + r * (cell + GAP) + cell / 2 + 3} textAnchor="end" className="fill-zinc-500 text-[10px]">
              {weekdayLabels[r]}
            </text>
          ))}
          {cells}
        </svg>
      )}
      <p className="mt-1 min-h-4 text-xs text-zinc-500">
        {hover === null
          ? "Hover over a day to see its first and last message."
          : `${dayLabel(hover)}: ${(counts.get(hover) ?? 0).toLocaleString()}${dayDetail?.(hover) ? ` · ${dayDetail(hover)}` : ""}`}
      </p>
      <div className="mt-2 flex items-center justify-end gap-1 text-[10px] text-zinc-500">
        Less
        {LEVEL_SWATCHES.map((swatch) => (
          <span key={swatch} className={`h-2.5 w-2.5 rounded-sm ${swatch}`} />
        ))}
        More
      </div>
    </div>
  );
}

function YearStep({ label, disabled, onClick, children }: { label: string; disabled: boolean; onClick: () => void; children: string }) {
  return (
    <button type="button" aria-label={label} disabled={disabled} className="rounded-md px-1.5 text-sm hover:bg-zinc-100 disabled:opacity-30 dark:hover:bg-zinc-800" onClick={onClick}>
      {children}
    </button>
  );
}
