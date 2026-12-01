// SPDX-License-Identifier: AGPL-3.0-or-later

import { useEffect, useMemo, useState } from "react";
import type { ComparisonStats, StatsBounds, StatsFilter } from "../../api";
import { ComparisonTable } from "./ComparisonTable";
import { Segmented } from "./WordsTab";
import type { TabContext } from "./common";
import { PeriodPicker } from "./PeriodPicker";
import { periodBefore, periodLabel, periodRange, type Period } from "./period";
import { statsKey, useStats } from "./useStats";

type Mode = "periods" | "conversations";

interface Props {
  ctx: TabContext;
  bounds: StatsBounds | null;
  periodA: Period;
}

/** Compare two periods or two conversations (conversations land in the next commit). */
export function CompareTab({ ctx, bounds, periodA }: Props) {
  const [mode, setMode] = useState<Mode>("periods");
  const [periodB, setPeriodB] = useState<Period>(() => periodBefore(periodA, bounds));

  useEffect(() => {
    setPeriodB(periodBefore(periodA, bounds));
  }, [periodA, bounds]);

  return (
    <div className="flex flex-col gap-4">
      <Segmented
        options={[
          { id: "periods", label: "Periods" },
          { id: "conversations", label: "Conversations" },
        ]}
        value={mode}
        onChange={setMode}
      />
      {mode === "periods" ? (
        <PeriodsCompare ctx={ctx} bounds={bounds} periodA={periodA} periodB={periodB} onPeriodB={setPeriodB} />
      ) : (
        <p className="py-16 text-center text-sm text-zinc-500">Conversation comparison is coming next.</p>
      )}
    </div>
  );
}

function PeriodsCompare({
  ctx,
  bounds,
  periodA,
  periodB,
  onPeriodB,
}: {
  ctx: TabContext;
  bounds: StatsBounds | null;
  periodA: Period;
  periodB: Period;
  onPeriodB: (p: Period) => void;
}) {
  const filterA = ctx.filter;
  const filterB = useMemo(() => filterFromPeriod(ctx.filter, periodB), [ctx.filter, periodB]);
  const { sessionGapMin, responseMaxMin, responseExcludeKinds } = ctx.options;
  const a = useStats<ComparisonStats>(ctx.cache, statsKey("compare", filterA, sessionGapMin, responseMaxMin, responseExcludeKinds), () =>
    ctx.api.statsCompare(filterA, ctx.options),
  );
  const b = useStats<ComparisonStats>(ctx.cache, statsKey("compare", filterB, sessionGapMin, responseMaxMin, responseExcludeKinds), () =>
    ctx.api.statsCompare(filterB, ctx.options),
  );

  return (
    <>
      <div className="flex flex-wrap items-end gap-x-6 gap-y-3 text-xs">
        <div>
          <p className="mb-1 font-medium text-zinc-500">Period A (from the filter bar)</p>
          <p className="rounded-md bg-zinc-100 px-2 py-1 dark:bg-zinc-800">{periodLabel(periodA)}</p>
        </div>
        <div>
          <p className="mb-1 font-medium text-zinc-500">Period B</p>
          <PeriodPicker bounds={bounds} period={periodB} onPeriod={onPeriodB} requireBounded={periodA.kind === "all"} />
        </div>
      </div>

      {a.error || b.error ? (
        <p className="text-sm text-red-500">{a.error ?? b.error}</p>
      ) : !a.data || !b.data ? (
        <p className="py-16 text-center text-sm text-zinc-500">Comparing periods...</p>
      ) : (
        <div className={`flex flex-col gap-4 transition-opacity ${a.loading || b.loading ? "opacity-60" : ""}`}>
          <ComparisonTable ctx={ctx} a={a.data} b={b.data} labelA={periodLabel(periodA)} labelB={periodLabel(periodB)} />
        </div>
      )}
    </>
  );
}

function filterFromPeriod(base: StatsFilter, period: Period): StatsFilter {
  const { fromMinute, toMinute } = periodRange(period);
  return { ...base, fromMinute, toMinute };
}
