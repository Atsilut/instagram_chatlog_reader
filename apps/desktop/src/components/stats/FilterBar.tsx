// SPDX-License-Identifier: AGPL-3.0-or-later

import type { ReactNode } from "react";
import type { StatsBounds, ThreadSummary } from "../../api";
import { personName } from "../../lib/format";
import { PeriodPicker } from "./PeriodPicker";
import type { Period } from "./period";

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
  const toggle = (id: number, on: boolean) => {
    const next = on ? [...selected, id] : selected.filter((s) => s !== id);
    if (next.length > 0) onSelected(thread.participants.map((p) => p.id).filter((p) => next.includes(p)));
  };

  return (
    <div className="flex flex-wrap items-center gap-x-5 gap-y-2 border-b border-zinc-200 px-5 py-2.5 text-xs dark:border-zinc-800">
      <Group label="Period">
        <PeriodPicker bounds={bounds} period={period} onPeriod={onPeriod} />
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
