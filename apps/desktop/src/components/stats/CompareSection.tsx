// SPDX-License-Identifier: AGPL-3.0-or-later

import type { ComparisonStats, PersonComparison } from "../../api";
import { avatarColor, formatDuration, formatHour, seriesFill, seriesStroke, seriesText } from "../../lib/format";
import { BarChart, Legend, type BarSeries } from "./charts/BarChart";
import { LineChart } from "./charts/LineChart";
import { ChartCard } from "./charts/StatCard";
import { nameOf, num, percent, scaled, type TabContext } from "./common";
import { statsKey, useStats } from "./useStats";

interface Metric {
  label: string;
  /** The number compared in the bar chart. */
  value: (p: PersonComparison, perThousand: boolean) => number;
  /** How the number reads in tooltips. */
  format: (value: number) => string;
}

const minutes = (value: number | null) => (value === null ? "–" : formatDuration(Math.round(value)));
const count = (p: PersonComparison, value: number, per: boolean) => scaled(value, p.messages, per);

const METRICS: Metric[] = [
  { label: "Messages", value: (p) => p.messages, format: (v) => num(v) },
  { label: "Words", value: (p, per) => count(p, p.words, per), format: (v) => num(v) },
  { label: "Avg length", value: (p) => p.avgChars, format: (v) => `${num(v)} chars` },
  { label: "Unique words", value: (p) => p.uniqueWords, format: (v) => num(v) },
  { label: "Emoji", value: (p, per) => count(p, p.emoji, per), format: (v) => num(v) },
  { label: "Questions", value: (p, per) => count(p, p.questions, per), format: (v) => num(v) },
  { label: "Double texts", value: (p, per) => count(p, p.doubleTexts, per), format: (v) => num(v) },
  { label: "Started", value: (p) => p.initiated, format: (v) => num(v) },
  { label: "Avg reply", value: (p) => p.responseAvgMinutes, format: (v) => minutes(v) },
  { label: "Media", value: (p, per) => count(p, p.mediaTotal, per), format: (v) => num(v) },
];

/** Rows of the side-by-side table. `onSelect` opens the messages behind a cell. */
const ROWS: {
  label: string;
  cell: (p: PersonComparison, per: boolean) => string;
  onSelect?: (p: PersonComparison, ctx: TabContext, name: string) => void;
}[] = [
  {
    label: "Messages",
    cell: (p) => num(p.messages),
    onSelect: (p, ctx, name) => p.messages > 0 && ctx.drill({ kind: "messages" }, `Messages · ${name}`, { participantId: p.participantId }),
  },
  { label: "Share of messages", cell: (p) => percent(p.messageShare) },
  { label: "Words", cell: (p, per) => num(count(p, p.words, per)) },
  { label: "Average length", cell: (p) => `${num(p.avgChars)} chars · ${num(p.avgWords)} words` },
  { label: "Unique words", cell: (p) => num(p.uniqueWords) },
  { label: "Emoji", cell: (p, per) => num(count(p, p.emoji, per)) },
  { label: "Different emoji", cell: (p) => `${num(p.uniqueEmoji)} · ${percent(p.emojiDiversity)} variety` },
  { label: "Messages with emoji", cell: (p) => percent(p.emojiShare) },
  {
    label: "Punctuation",
    cell: (p, per) =>
      p.punctuation
        .filter((m) => m.count > 0)
        .map((m) => `${m.mark} ${num(count(p, m.count, per))}`)
        .join(" · ") || "–",
  },
  {
    label: "Replies",
    cell: (p) => num(p.responses),
    onSelect: (p, ctx, name) =>
      p.responses > 0 &&
      ctx.drill({ kind: "responseBucket", min: 0, max: ctx.options.responseMaxMin ?? 6 * 60 }, `Replies · ${name}`, {
        participantId: p.participantId,
      }),
  },
  { label: "Reply time", cell: (p) => (p.responses ? `${minutes(p.responseAvgMinutes)} avg · ${minutes(p.responseMedianMinutes)} median` : "–") },
  { label: "Started conversations", cell: (p) => `${num(p.initiated)} · ${percent(p.initiationShare)}` },
  { label: "Double texts", cell: (p, per) => `${num(count(p, p.doubleTexts, per))} · ${percent(p.doubleTextShare)} of turns` },
  { label: "Questions", cell: (p, per) => `${num(count(p, p.questions, per))} · ${percent(p.questionShare)} of messages` },
  { label: "Media", cell: (p, per) => num(count(p, p.mediaTotal, per)) },
  { label: "Links", cell: (p, per) => num(count(p, p.links, per)) },
  { label: "Busiest hour", cell: (p) => (p.peakHour === null ? "–" : formatHour(p.peakHour)) },
];

/** Each person's habits side by side; meant for chats with more than one person reported. */
export function CompareSection({ ctx }: { ctx: TabContext }) {
  const { sessionGapMin, responseMaxMin, responseExcludeKinds } = ctx.options;
  const result = useStats<ComparisonStats>(ctx.cache, statsKey("compare", ctx.filter, sessionGapMin, responseMaxMin, responseExcludeKinds), () =>
    ctx.api.statsCompare(ctx.filter, ctx.options),
  );
  if (result.error) return <p className="text-sm text-red-500">{result.error}</p>;
  if (!result.data) return <p className="py-6 text-center text-sm text-zinc-500">Comparing people...</p>;
  return (
    <div className={`flex flex-col gap-4 transition-opacity ${result.loading ? "opacity-60" : ""}`}>
      <Compare c={result.data} ctx={ctx} />
    </div>
  );
}

function Compare({ c, ctx }: { c: ComparisonStats; ctx: TabContext }) {
  const per = ctx.perThousand;
  const name = (id: number) => nameOf(ctx.thread, id);
  const series: BarSeries[] = c.people.map((p) => ({ name: name(p.participantId), fill: seriesFill(p.participantId) }));
  const legend = <Legend items={c.people.map((p) => ({ name: name(p.participantId), color: avatarColor(p.participantId) }))} />;
  const groups = METRICS.map((m) => {
    const values = c.people.map((p) => m.value(p, per));
    const top = Math.max(...values);
    return {
      label: m.label,
      values: values.map((v) => (top > 0 ? (v / top) * 100 : 0)),
      title: `${m.label} — ${c.people.map((p, i) => `${name(p.participantId)} ${m.format(values[i])}`).join(", ")}`,
    };
  });
  const total = c.people.reduce((sum, p) => sum + p.messages, 0);
  const everyone = Array.from({ length: 24 }, (_, h) => (total ? c.people.reduce((sum, p, i) => sum + p.messages * c.hourlyShare[i][h], 0) / total : 0));

  return (
    <>
      <h3 className="-mb-2 text-sm font-semibold">Side by side</h3>
      <ChartCard title="Compared with the leader" note={per ? "100% is the highest, per 1,000 messages where counted" : "100% is the highest of each"}>
        <BarChart groups={groups} series={series} labelWidth={72} format={(v) => `${Math.round(v)}%`} />
        {legend}
      </ChartCard>

      <ChartCard title="When each person writes" note="share of their own messages per hour">
        <LineChart
          values={everyone}
          label={formatHour}
          lines={c.people.map((p, i) => ({
            name: name(p.participantId),
            values: c.hourlyShare[i],
            stroke: seriesStroke(p.participantId),
            fill: seriesFill(p.participantId),
            text: seriesText(p.participantId),
          }))}
          totalName="Everyone"
          format={(v) => percent(v)}
        />
        <Legend items={[{ name: "Everyone", color: "bg-zinc-700 dark:bg-zinc-200" }, ...c.people.map((p) => ({ name: name(p.participantId), color: avatarColor(p.participantId) }))]} />
      </ChartCard>

      <ChartCard title="Habits per person" note={per ? "counts per 1,000 of each person's messages · click Messages or Replies to list them" : "click Messages or Replies to list them"}>
        <div className="overflow-x-auto">
          <table className="w-full text-sm tabular-nums">
            <thead className="text-xs text-zinc-500">
              <tr className="text-right">
                <th className="py-1.5 pr-3 text-left font-medium" />
                {c.people.map((p) => (
                  <th key={p.participantId} className="max-w-48 truncate px-2 font-medium">
                    {name(p.participantId)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {ROWS.map((row) => (
                <tr key={row.label} className="border-t border-zinc-100 text-right dark:border-zinc-800/70">
                  <td className="py-1.5 pr-3 text-left text-zinc-500">{row.label}</td>
                  {c.people.map((p) => (
                    <td key={p.participantId} className="px-2">
                      {row.onSelect ? (
                        <button type="button" className="hover:underline" onClick={() => row.onSelect!(p, ctx, name(p.participantId))}>
                          {row.cell(p, per)}
                        </button>
                      ) : (
                        row.cell(p, per)
                      )}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </ChartCard>
    </>
  );
}
