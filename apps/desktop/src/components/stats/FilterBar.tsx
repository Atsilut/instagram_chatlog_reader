// SPDX-License-Identifier: AGPL-3.0-or-later

import type { ReactNode } from "react";
import type { StatsBounds, ThreadSummary } from "../../api";
import { formatMonthIndex, personName } from "../../lib/format";
import { DateField } from "../DateField";
import { minuteIso, yearsBetween, type Period } from "./period";

interface Props {
  thread: ThreadSummary;
  bounds: StatsBounds | null;
  period: Period;
  onPeriod: (period: Period) => void;
  /** Selected participant ids; every participant when nobody is filtered out. */
  selected: number[];
  onSelected: (ids: number[]) => void;
  perThousand: boolean;
  onPerThousand: (on: boolean) => void;
}

export function FilterBar({ thread, bounds, period, onPeriod, selected, onSelected, perThousand, onPerThousand }: Props) {
  const years = bounds ? yearsBetween(bounds.firstMinute, bounds.lastMinute) : [];
  const latestYear = years[0] ?? new Date().getUTCFullYear();
  const year = period.kind === "year" || period.kind === "month" ? period.year : latestYear;

  const changeKind = (kind: Period["kind"]) => {
    if (kind === "all") onPeriod({ kind });
    else if (kind === "year") onPeriod({ kind, year });
    else if (kind === "month") onPeriod({ kind, year, month: period.kind === "month" ? period.month : 0 });
    else onPeriod({ kind, from: bounds ? minuteIso(bounds.firstMinute) : "", to: bounds ? minuteIso(bounds.lastMinute) : "" });
  };

  const toggle = (id: number, on: boolean) => {
    const next = on ? [...selected, id] : selected.filter((s) => s !== id);
    if (next.length > 0) onSelected(thread.participants.map((p) => p.id).filter((p) => next.includes(p)));
  };

  return (
    <div className="flex flex-wrap items-center gap-x-5 gap-y-2 border-b border-zinc-200 px-5 py-2.5 text-xs dark:border-zinc-800">
      <Group label="Period">
        <Select value={period.kind} onChange={(v) => changeKind(v as Period["kind"])}>
          <option value="all">All time</option>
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
      </Group>

      <Group label="People">
        {thread.participants.map((p) => (
          <label key={p.id} className="flex items-center gap-1.5">
            <input
              type="checkbox"
              className="accent-indigo-600"
              checked={selected.includes(p.id)}
              disabled={selected.length === 1 && selected.includes(p.id)}
              onChange={(e) => toggle(p.id, e.target.checked)}
            />
            <span className="max-w-32 truncate">{p.isOwner ? `${personName(p)} (you)` : personName(p)}</span>
          </label>
        ))}
      </Group>

      <label className="flex items-center gap-1.5" title="Divide per-person counts by that person's messages, times 1,000, so people who write more can be compared fairly.">
        <input type="checkbox" className="accent-indigo-600" checked={perThousand} onChange={(e) => onPerThousand(e.target.checked)} />
        Per 1,000 messages
      </label>
    </div>
  );
}

function Group({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <span className="font-medium text-zinc-500">{label}</span>
      {children}
    </div>
  );
}

function Select({ value, onChange, children }: { value: string; onChange: (value: string) => void; children: ReactNode }) {
  return (
    <select className="rounded-md bg-zinc-100 px-2 py-1 outline-none dark:bg-zinc-900" value={value} onChange={(e) => onChange(e.target.value)}>
      {children}
    </select>
  );
}
