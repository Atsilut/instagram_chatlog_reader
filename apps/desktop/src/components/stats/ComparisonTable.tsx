// SPDX-License-Identifier: AGPL-3.0-or-later

import type { ComparisonStats, PersonComparison } from "../../api";
import { avatarColor, formatDuration, formatHour } from "../../lib/format";
import { Legend } from "./charts/BarChart";
import { LineChart } from "./charts/LineChart";
import { ChartCard } from "./charts/StatCard";
import { nameOf, num, percent, scaled, type TabContext } from "./common";

const minutes = (value: number | null) => (value === null ? "–" : formatDuration(Math.round(value)));
const count = (p: PersonComparison, value: number, per: boolean) => scaled(value, p.messages, per);

interface Metric {
  label: string;
  /** Raw value used for the change. */
  value: (p: PersonComparison, per: boolean) => number;
  /** How the number reads in the table. */
  format: (value: number, p: PersonComparison, per: boolean) => string;
  /** Treat as a 0..1 share when highlighting changes. */
  share?: boolean;
}

const METRICS: Metric[] = [
  { label: "Messages", value: (p) => p.messages, format: (v) => num(v) },
  { label: "Share of messages", value: (p) => p.messageShare, format: (v) => percent(v), share: true },
  { label: "Words", value: (p, per) => count(p, p.words, per), format: (v) => num(v) },
  { label: "Average length", value: (p) => p.avgChars, format: (v, p) => `${num(v)} chars · ${num(p.avgWords)} words` },
  { label: "Unique words", value: (p) => p.uniqueWords, format: (v) => num(v) },
  { label: "Emoji", value: (p, per) => count(p, p.emoji, per), format: (v) => num(v) },
  { label: "Messages with emoji", value: (p) => p.emojiShare, format: (v) => percent(v), share: true },
  { label: "Replies", value: (p) => p.responses, format: (v) => num(v) },
  {
    label: "Reply time",
    value: (p) => p.responseAvgMinutes,
    format: (v, p) => (p.responses ? `${minutes(v)} avg · ${minutes(p.responseMedianMinutes)} median` : "–"),
  },
  { label: "Started conversations", value: (p) => p.initiated, format: (v, p) => `${num(v)} · ${percent(p.initiationShare)}` },
  { label: "Double texts", value: (p, per) => count(p, p.doubleTexts, per), format: (v, p) => `${num(v)} · ${percent(p.doubleTextShare)} of turns` },
  { label: "Questions", value: (p, per) => count(p, p.questions, per), format: (v, p) => `${num(v)} · ${percent(p.questionShare)} of messages` },
  { label: "Media", value: (p, per) => count(p, p.mediaTotal, per), format: (v) => num(v) },
  { label: "Links", value: (p, per) => count(p, p.links, per), format: (v) => num(v) },
  { label: "Busiest hour", value: (p) => p.peakHour ?? -1, format: (_v, p) => (p.peakHour === null ? "–" : formatHour(p.peakHour)) },
];

/** A change is highlighted when it is at least 10%, or 2 percentage points for shares. */
function changeTone(a: number, b: number, share: boolean | undefined): "up" | "down" | null {
  if (!Number.isFinite(a) || !Number.isFinite(b) || a === b) return null;
  if (share) {
    if (Math.abs(b - a) < 0.02) return null;
    return b > a ? "up" : "down";
  }
  if (a === 0) return b === 0 ? null : "up";
  if (Math.abs(b - a) / Math.abs(a) < 0.1) return null;
  return b > a ? "up" : "down";
}

function changeLabel(a: number, b: number, share: boolean | undefined): string {
  if (!Number.isFinite(a) || !Number.isFinite(b)) return "–";
  if (share) {
    const pts = (b - a) * 100;
    if (Math.abs(pts) < 0.05) return "0 pp";
    return `${pts > 0 ? "+" : ""}${num(pts)} pp`;
  }
  if (a === 0) return b === 0 ? "0%" : "new";
  const pct = ((b - a) / Math.abs(a)) * 100;
  return `${pct > 0 ? "+" : ""}${num(pct)}%`;
}

interface Props {
  ctx: TabContext;
  a: ComparisonStats;
  b: ComparisonStats;
  labelA: string;
  labelB: string;
}

/** Side-by-side habits for two filters, with changes highlighted. */
export function ComparisonTable({ ctx, a, b, labelA, labelB }: Props) {
  const per = ctx.perThousand;
  const people = a.people.filter((p) => b.people.some((q) => q.participantId === p.participantId));
  const byB = new Map(b.people.map((p) => [p.participantId, p]));
  const hourlyA = averageHourly(a);
  const hourlyB = averageHourly(b);

  return (
    <>
      <ChartCard title="Side by side" note={per ? "counts per 1,000 of each person's messages where noted" : undefined}>
        <div className="overflow-x-auto">
          <table className="w-full text-sm tabular-nums">
            <thead className="text-xs text-zinc-500">
              <tr className="text-right">
                <th className="py-1.5 pr-3 text-left font-medium">Metric</th>
                {people.map((p) => (
                  <th key={p.participantId} colSpan={3} className="border-l border-zinc-100 px-2 font-medium dark:border-zinc-800">
                    <span className="inline-flex items-center gap-1.5">
                      <span className={`h-2 w-2 rounded-full ${avatarColor(p.participantId)}`} />
                      {nameOf(ctx.thread, p.participantId)}
                    </span>
                  </th>
                ))}
              </tr>
              <tr className="text-right">
                <th className="py-1 pr-3 text-left font-medium" />
                {people.map((p) => (
                  <FragmentHeads key={p.participantId} labelA={labelA} labelB={labelB} />
                ))}
              </tr>
            </thead>
            <tbody>
              {METRICS.map((m) => (
                <tr key={m.label} className="border-t border-zinc-100 text-right dark:border-zinc-800/70">
                  <td className="py-1.5 pr-3 text-left text-zinc-500">{m.label}</td>
                  {people.map((pa) => {
                    const pb = byB.get(pa.participantId)!;
                    const va = m.value(pa, per);
                    const vb = m.value(pb, per);
                    const tone = m.label === "Busiest hour" ? null : changeTone(va, vb, m.share);
                    return (
                      <FragmentCells
                        key={pa.participantId}
                        a={m.format(va, pa, per)}
                        b={m.format(vb, pb, per)}
                        change={m.label === "Busiest hour" ? (pa.peakHour === pb.peakHour ? "same" : "changed") : changeLabel(va, vb, m.share)}
                        tone={tone}
                      />
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </ChartCard>

      <ChartCard title="When people write" note="share of messages per hour across everyone selected">
        <LineChart
          values={hourlyA}
          label={formatHour}
          lines={[
            {
              name: labelB,
              values: hourlyB,
              stroke: "stroke-amber-500",
              fill: "fill-amber-500",
              text: "text-amber-700 dark:text-amber-300",
            },
          ]}
          totalName={labelA}
          format={(v) => percent(v)}
        />
        <Legend
          items={[
            { name: labelA, color: "bg-zinc-700 dark:bg-zinc-200" },
            { name: labelB, color: "bg-amber-500" },
          ]}
        />
      </ChartCard>
    </>
  );
}

function FragmentHeads({ labelA, labelB }: { labelA: string; labelB: string }) {
  return (
    <>
      <th className="border-l border-zinc-100 px-2 font-medium dark:border-zinc-800">{labelA}</th>
      <th className="px-2 font-medium">{labelB}</th>
      <th className="px-2 font-medium">Change</th>
    </>
  );
}

function FragmentCells({ a, b, change, tone }: { a: string; b: string; change: string; tone: "up" | "down" | null }) {
  const toneClass =
    tone === "up" ? "text-emerald-600 dark:text-emerald-400" : tone === "down" ? "text-rose-600 dark:text-rose-400" : "text-zinc-500";
  return (
    <>
      <td className="border-l border-zinc-100 px-2 dark:border-zinc-800">{a}</td>
      <td className="px-2">{b}</td>
      <td className={`px-2 ${toneClass}`}>{change}</td>
    </>
  );
}

/** Message-weighted average of each person's hourly share. */
function averageHourly(c: ComparisonStats): number[] {
  const total = c.people.reduce((sum, p) => sum + p.messages, 0);
  return Array.from({ length: 24 }, (_, h) =>
    total ? c.people.reduce((sum, p, i) => sum + p.messages * (c.hourlyShare[i]?.[h] ?? 0), 0) / total : 0,
  );
}
