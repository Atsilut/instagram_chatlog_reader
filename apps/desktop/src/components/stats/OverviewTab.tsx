// SPDX-License-Identifier: AGPL-3.0-or-later

import type { OverviewStats } from "../../api";
import { avatarColor, dayNumber, formatDayNumber, formatMonthIndex, seriesFill, seriesStroke, seriesText } from "../../lib/format";
import { Legend } from "./charts/BarChart";
import { ChartCard, StatCard } from "./charts/StatCard";
import { LineChart } from "./charts/LineChart";
import { nameOf, num, percent, TabBody, type TabContext } from "./common";
import { statsKey, useStats } from "./useStats";

/** One overview request serves both the Overview and Messages tabs. */
export function useOverview(ctx: TabContext) {
  return useStats<OverviewStats>(ctx.cache, statsKey("overview", ctx.filter), () => ctx.api.statsOverview(ctx.filter));
}

export function OverviewTab({ ctx }: { ctx: TabContext }) {
  const result = useOverview(ctx);
  return (
    <TabBody result={result} isEmpty={(o) => o.total.messages === 0}>
      {(o) => <Overview o={o} ctx={ctx} />}
    </TabBody>
  );
}

function Overview({ o, ctx }: { o: OverviewStats; ctx: TabContext }) {
  const t = o.total;
  const day = (minute: number | null) => (minute === null ? "" : formatDayNumber(dayNumber(minute)));
  return (
    <>
      <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4">
        <StatCard label="Messages" value={num(t.messages)} hint={t.likes ? `${num(t.likes)} likes included` : undefined} />
        <StatCard label="Words" value={num(t.words)} />
        <StatCard label="Characters" value={num(t.characters)} />
        <StatCard label="Unique words" value={num(t.uniqueWords)} />
        <StatCard label="Average message length" value={`${num(t.avgChars)} chars`} hint={`over ${num(t.textMessages)} text messages`} />
        <StatCard label="Average words per message" value={num(t.avgWords)} />
        <StatCard label="Messages per day" value={num(t.perDay)} hint={`${num(t.perActiveDay)} per active day`} />
        <StatCard label="Messages per month" value={num(t.perMonth)} />
        <StatCard label="Media shared" value={num(t.mediaTotal)} />
        <StatCard label="Links shared" value={num(t.links)} />
        <StatCard label="Active days" value={num(o.activeDays)} hint={`of ${num(o.spanDays)} days (${percent(o.spanDays ? o.activeDays / o.spanDays : 0)})`} />
        <StatCard label="Duration" value={`${num(o.spanDays)} days`} hint={`${day(o.firstMinute)} – ${day(o.lastMinute)}`} />
      </div>

      <ChartCard title="Who sends the messages">
        <div className="flex h-3 overflow-hidden rounded-full bg-zinc-100 dark:bg-zinc-800">
          {o.people
            .filter((p) => p.messages > 0)
            .map((p) => (
              <div key={p.participantId} className={avatarColor(p.participantId)} style={{ width: `${p.share * 100}%` }} title={`${nameOf(ctx.thread, p.participantId)}: ${percent(p.share)}`} />
            ))}
        </div>
        <ul className="mt-3 grid gap-1.5 text-sm sm:grid-cols-2">
          {o.people.map((p) => (
            <li key={p.participantId} className="flex items-center gap-2">
              <span className={`h-2.5 w-2.5 shrink-0 rounded-full ${avatarColor(p.participantId)}`} />
              <span className="min-w-0 flex-1 truncate">{nameOf(ctx.thread, p.participantId)}</span>
              <span className="text-zinc-500 tabular-nums">
                {num(p.messages)} · {percent(p.share)}
              </span>
            </li>
          ))}
        </ul>
      </ChartCard>

      {o.months.length > 1 && (
        <ChartCard title="Messages per month" note="click a month to list its messages">
          <LineChart
            values={o.months.map((m) => m.total)}
            lines={
              o.people.length > 1
                ? o.people.map((p, i) => ({
                    name: nameOf(ctx.thread, p.participantId),
                    values: o.months.map((m) => m.byPerson[i] ?? 0),
                    stroke: seriesStroke(p.participantId),
                    fill: seriesFill(p.participantId),
                    text: seriesText(p.participantId),
                  }))
                : []
            }
            label={(i) => formatMonthIndex(o.months[i].month)}
            onSelect={(i) => o.months[i].total > 0 && ctx.drill({ kind: "month", month: o.months[i].month }, formatMonthIndex(o.months[i].month))}
          />
          {o.people.length > 1 && (
            <Legend items={[{ name: "Total", color: "bg-zinc-700 dark:bg-zinc-200" }, ...o.people.map((p) => ({ name: nameOf(ctx.thread, p.participantId), color: avatarColor(p.participantId) }))]} />
          )}
        </ChartCard>
      )}
    </>
  );
}
