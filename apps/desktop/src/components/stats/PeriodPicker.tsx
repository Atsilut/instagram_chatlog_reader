// SPDX-License-Identifier: AGPL-3.0-or-later

import type { StatsBounds } from "../../api";
import { formatMonthIndex } from "../../lib/format";
import { DateField } from "../DateField";
import { minuteIso, yearsBetween, type Period } from "./period";

interface Props {
  bounds: StatsBounds | null;
  period: Period;
  onPeriod: (period: Period) => void;
  /** Hide the "All time" option, for example when picking period B. */
  requireBounded?: boolean;
}

/** Year, month or custom range controls shared by the filter bar and Compare tab. */
export function PeriodPicker({ bounds, period, onPeriod, requireBounded = false }: Props) {
  const years = bounds ? yearsBetween(bounds.firstMinute, bounds.lastMinute) : [];
  const latestYear = years[0] ?? new Date().getUTCFullYear();
  const year = period.kind === "year" || period.kind === "month" ? period.year : latestYear;

  const changeKind = (kind: Period["kind"]) => {
    if (kind === "all") onPeriod({ kind });
    else if (kind === "year") onPeriod({ kind, year });
    else if (kind === "month") onPeriod({ kind, year, month: period.kind === "month" ? period.month : 0 });
    else onPeriod({ kind, from: bounds ? minuteIso(bounds.firstMinute) : "", to: bounds ? minuteIso(bounds.lastMinute) : "" });
  };

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <Select value={period.kind} onChange={(v) => changeKind(v as Period["kind"])}>
        {!requireBounded && <option value="all">All time</option>}
        <option value="year">Year</option>
        <option value="month">Month</option>
        <option value="range">Custom</option>
      </Select>
      {(period.kind === "year" || period.kind === "month") && (
        <Select value={String(year)} onChange={(v) => onPeriod({ ...period, year: Number(v) })}>
          {years.map((y) => (
            <option key={y} value={y}>
              {y}
            </option>
          ))}
        </Select>
      )}
      {period.kind === "month" && (
        <Select value={String(period.month)} onChange={(v) => onPeriod({ ...period, month: Number(v) })}>
          {Array.from({ length: 12 }, (_, m) => (
            <option key={m} value={m}>
              {formatMonthIndex(m, false)}
            </option>
          ))}
        </Select>
      )}
      {period.kind === "range" && (
        <div className="flex w-72 items-center gap-1.5">
          <DateField value={period.from} onChange={(from) => onPeriod({ ...period, from })} />
          <span className="text-zinc-400">–</span>
          <DateField value={period.to} onChange={(to) => onPeriod({ ...period, to })} align="right" />
        </div>
      )}
    </div>
  );
}

function Select({ value, onChange, children }: { value: string; onChange: (value: string) => void; children: React.ReactNode }) {
  return (
    <select className="rounded-md bg-zinc-100 px-2 py-1 outline-none dark:bg-zinc-900" value={value} onChange={(e) => onChange(e.target.value)}>
      {children}
    </select>
  );
}
