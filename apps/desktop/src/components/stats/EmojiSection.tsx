// SPDX-License-Identifier: AGPL-3.0-or-later

import type { EmojiStats, LabelCount } from "../../api";
import { avatarColor, formatMonthIndex, seriesFill } from "../../lib/format";
import { BarChart, Legend, type BarSeries } from "./charts/BarChart";
import { LineChart } from "./charts/LineChart";
import { RankBars } from "./charts/RankBars";
import { ChartCard, StatCard } from "./charts/StatCard";
import { nameOf, num, percent, scaled, type TabContext } from "./common";
import type { StatsResult } from "./useStats";

const RANKED_EMOJI = 20;
const PERSON_DISTINCTIVE = 8;
const STRETCHED_SHOWN = 12;

const PUNCTUATION_LABELS: Record<string, string> = {
  "!": "!",
  "!!": "!!",
  "?": "?",
  "??": "??",
  "?!": "?!",
  "...": "…",
};

function laughLabel(label: string): string {
  return label === "other" ? "other laughs" : label;
}

export function EmojiSection({ result, ctx }: { result: StatsResult<EmojiStats>; ctx: TabContext }) {
  return (
    <>
      <h2 className="mt-4 text-base font-semibold">Emoji and expressions</h2>
      {result.error ? (
        <p className="text-sm text-red-500">{result.error}</p>
      ) : !result.data ? (
        <p className="py-8 text-center text-sm text-zinc-500">Counting emoji...</p>
      ) : (
        <div className={`flex flex-col gap-4 transition-opacity ${result.loading ? "opacity-60" : ""}`}>
          <Emoji e={result.data} ctx={ctx} />
        </div>
      )}
    </>
  );
}

function Emoji({ e, ctx }: { e: EmojiStats; ctx: TabContext }) {
  const per = ctx.perThousand;
  const ids = e.people.map((p) => p.participantId);
  const names = ids.map((id) => nameOf(ctx.thread, id));
  const many = ids.length > 1;
  const series: BarSeries[] = ids.map((id, i) => ({ name: names[i], fill: seriesFill(id) }));
  const legend = many && <Legend items={ids.map((id, i) => ({ name: names[i], color: avatarColor(id) }))} />;
  const perNote = per ? "per 1,000 of each person's messages" : undefined;
  const perPerson = (values: number[]) => values.map((v, p) => scaled(v, e.people[p].messages, per));
  const rows = (counts: LabelCount[], label: (l: string) => string = (l) => l) => counts.map((c) => ({ label: label(c.label), values: perPerson(c.byPerson) }));
  const favourite = (p: number) => e.topEmoji.reduce<LabelCount | null>((best, c) => (c.byPerson[p] > (best?.byPerson[p] ?? 0) ? c : best), null);
  const x = e.expressions;

  return (
    <>
      <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4">
        <StatCard label="Emoji used" value={num(e.emoji)} />
        <StatCard label="Different emoji" value={num(e.uniqueEmoji)} hint={e.emoji ? `${percent(e.diversity)} of emoji used` : undefined} />
        <StatCard label="Messages with emoji" value={percent(e.emojiShare)} hint={`${num(e.messagesWithEmoji)} of ${num(e.messages)}`} />
        <StatCard
          label="Most used"
          value={e.topEmoji[0]?.label ?? "–"}
          hint={e.topEmoji[0] ? `${num(e.topEmoji[0].total)} times` : undefined}
          onClick={e.topEmoji[0] ? () => ctx.drill({ kind: "emoji", emoji: e.topEmoji[0].label }, e.topEmoji[0].label, { terms: [e.topEmoji[0].label] }) : undefined}
        />
      </div>

      {e.topEmoji.length > 0 && (
        <ChartCard title="Top emoji" note={`${perNote ? `${perNote} · ` : ""}click to list messages`}>
          <RankBars
            rows={rows(e.topEmoji.slice(0, RANKED_EMOJI))}
            series={series}
            labelWidth={36}
            rowHeight={26}
            labelClass="text-base"
            format={(v) => num(v)}
            onSelect={(i) => {
              const emoji = e.topEmoji[i];
              if (emoji) ctx.drill({ kind: "emoji", emoji: emoji.label }, emoji.label, { terms: [emoji.label] });
            }}
          />
          {legend}
        </ChartCard>
      )}

      {many && (
        <ChartCard title="Emoji by person" note={perNote}>
          <div className="overflow-x-auto">
            <table className="w-full text-sm tabular-nums">
              <thead className="text-xs text-zinc-500">
                <tr className="text-right">
                  <th className="py-1.5 pr-3 text-left font-medium">Person</th>
                  <th className="px-2 font-medium">Emoji</th>
                  <th className="px-2 font-medium">Different</th>
                  <th className="px-2 font-medium">Messages with emoji</th>
                  <th className="px-2 font-medium">Favourite</th>
                  <th className="pl-3 text-left font-medium">Distinctive</th>
                </tr>
              </thead>
              <tbody>
                {e.people.map((p, i) => (
                  <tr key={p.participantId} className="border-t border-zinc-100 text-right dark:border-zinc-800/70">
                    <td className="max-w-48 truncate py-1.5 pr-3 text-left">{names[i]}</td>
                    <td className="px-2">{num(scaled(p.emoji, p.messages, per))}</td>
                    <td className="px-2">{num(p.uniqueEmoji)}</td>
                    <td className="px-2">{percent(p.emojiShare)}</td>
                    <td className="px-2 text-base">{favourite(i)?.label ?? "–"}</td>
                    <td className="pl-3 text-left text-base" title="Used more than by everyone else">
                      {p.distinctive.length ? (
                        p.distinctive.slice(0, PERSON_DISTINCTIVE).map((d) => (
                          <button
                            key={d.emoji}
                            type="button"
                            className="mr-1 hover:opacity-70"
                            title={`List ${names[i]}'s messages with ${d.emoji}`}
                            onClick={() => ctx.drill({ kind: "emoji", emoji: d.emoji }, `${d.emoji} · ${names[i]}`, { participantId: p.participantId, terms: [d.emoji] })}
                          >
                            {d.emoji}
                          </button>
                        ))
                      ) : (
                        <span className="text-sm text-zinc-500">–</span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </ChartCard>
      )}

      <div className="grid gap-4 lg:grid-cols-2">
        {e.months.length > 1 && (
          <ChartCard title="Emoji per month" note="click a month to list its messages">
            <LineChart
              values={e.months.map((m) => m.total)}
              label={(i) => formatMonthIndex(e.months[i].month)}
              onSelect={(i) => e.months[i].total > 0 && ctx.drill({ kind: "month", month: e.months[i].month }, formatMonthIndex(e.months[i].month))}
            />
          </ChartCard>
        )}
        <ChartCard title="Emoji written together">
          {e.sequences.length ? (
            <ol className="flex flex-wrap gap-1.5">
              {e.sequences.map((s) => (
                <li key={s.label} className="rounded-full bg-zinc-100 px-2 py-0.5 dark:bg-zinc-800" title={many ? s.byPerson.map((v, p) => `${names[p]}: ${num(v)}`).join("\n") : undefined}>
                  <span className="text-base">{s.label}</span>
                  <span className="ml-1.5 text-xs text-zinc-500 tabular-nums">{num(s.total)}</span>
                </li>
              ))}
            </ol>
          ) : (
            <p className="text-sm text-zinc-500">No emoji sequences in this period.</p>
          )}
        </ChartCard>
      </div>

      <div className="grid gap-4 lg:grid-cols-2">
        <ChartCard title="Laughter" note={`${perNote ? `${perNote} · ` : ""}click to list laughing messages`}>
          {x.laughter.length ? (
            <RankBars
              rows={rows(x.laughter, laughLabel)}
              series={series}
              labelWidth={84}
              format={(v) => num(v)}
              onSelect={() => ctx.drill({ kind: "category", category: "laughter" }, "Laughter")}
            />
          ) : (
            <p className="text-sm text-zinc-500">No laughs in this period.</p>
          )}
          {legend}
        </ChartCard>
        <ChartCard title="Emoticons" note={perNote}>
          {x.emoticons.length ? <RankBars rows={rows(x.emoticons)} series={series} labelWidth={48} format={(v) => num(v)} /> : <p className="text-sm text-zinc-500">No emoticons in this period.</p>}
          {legend}
        </ChartCard>
      </div>

      <div className="grid gap-4 lg:grid-cols-2">
        <ChartCard title="Punctuation" note={perNote ?? "a run of marks counts once"}>
          <BarChart
            groups={Object.keys(PUNCTUATION_LABELS).map((label) => ({
              label: PUNCTUATION_LABELS[label],
              values: perPerson(x.punctuation.find((c) => c.label === label)?.byPerson ?? ids.map(() => 0)),
            }))}
            series={series}
            format={(v) => num(v)}
          />
          {legend}
        </ChartCard>
        <ChartCard title="Shouting and stretching" note={perNote}>
          <div className="overflow-x-auto">
            <table className="w-full text-sm tabular-nums">
              <thead className="text-xs text-zinc-500">
                <tr className="text-right">
                  <th className="py-1.5 pr-3 text-left font-medium">Person</th>
                  <th className="px-2 font-medium">ALL-CAPS messages</th>
                  <th className="pl-2 font-medium">Stretched words</th>
                </tr>
              </thead>
              <tbody>
                {e.people.map((p, i) => (
                  <tr key={p.participantId} className="border-t border-zinc-100 text-right dark:border-zinc-800/70">
                    <td className="max-w-48 truncate py-1.5 pr-3 text-left">{names[i]}</td>
                    <td className="px-2">{num(scaled(x.allCapsByPerson[i], p.messages, per))}</td>
                    <td className="pl-2">{num(scaled(x.stretchedByPerson[i], p.messages, per))}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {x.stretched.length > 0 && (
            <ol className="mt-3 flex flex-wrap gap-1.5">
              {x.stretched.slice(0, STRETCHED_SHOWN).map((s) => (
                <li key={s.word} className="rounded-full bg-zinc-100 px-2 py-0.5 text-sm dark:bg-zinc-800" title={`counted as “${s.word}”`}>
                  {s.longest}
                  <span className="ml-1.5 text-xs text-zinc-500 tabular-nums">{num(s.total)}</span>
                </li>
              ))}
            </ol>
          )}
        </ChartCard>
      </div>
    </>
  );
}
