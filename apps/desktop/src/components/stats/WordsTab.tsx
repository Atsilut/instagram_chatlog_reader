// SPDX-License-Identifier: AGPL-3.0-or-later

import { useState, type ReactNode } from "react";
import type { Capitalization, EmojiStats, StatsFilter, WordCategory, WordCount, WordStats, WordTimeline } from "../../api";
import { avatarColor, formatMonthIndex, seriesFill, seriesStroke, seriesText } from "../../lib/format";
import { hideWord } from "../../lib/statsSettings";
import { BarChart, Legend, type BarSeries } from "./charts/BarChart";
import { LineChart } from "./charts/LineChart";
import { RankBars } from "./charts/RankBars";
import { ChartCard, StatCard } from "./charts/StatCard";
import { WordCloud } from "./charts/WordCloud";
import { nameOf, num, percent, scaled, TabBody, type TabContext } from "./common";
import { EmojiSection } from "./EmojiSection";
import { periodRange } from "./period";
import { statsKey, useStats } from "./useStats";

/** Limits `base` to one calendar month (`year * 12 + month0`). */
function monthFilter(base: StatsFilter, month: number): StatsFilter {
  const { fromMinute, toMinute } = periodRange({ kind: "month", year: Math.floor(month / 12), month: month % 12 });
  return { ...base, fromMinute, toMinute };
}

function openWord(ctx: TabContext, word: string, opts?: { participantId?: number; title?: string }) {
  const phrase = word.includes(" ");
  ctx.drill(
    phrase ? { kind: "phrase", phrase: word } : { kind: "word", word },
    opts?.title ?? word,
    { participantId: opts?.participantId, terms: word.split(/\s+/).filter(Boolean) },
  );
}

const TABLE_WORDS = 30;
const PERSON_DISTINCTIVE = 15;
const SHARED_SHOWN = 40;
const RANKED_PHRASES = 20;

const CATEGORY_LABELS: Record<WordCategory, string> = {
  laughter: "Laughter",
  agreement: "Agreement",
  surprise: "Surprise",
  affection: "Affection",
  intensifiers: "Intensifiers",
  abbreviations: "Abbreviations",
  slang: "Slang",
};

const CASES: { key: keyof Capitalization; pattern: "lower" | "capitalized" | "upper" | "mixed"; label: string }[] = [
  { key: "lowercase", pattern: "lower", label: "all lowercase" },
  { key: "capitalized", pattern: "capitalized", label: "Starts with a capital" },
  { key: "allCaps", pattern: "upper", label: "ALL CAPS" },
  { key: "mixed", pattern: "mixed", label: "mIxEd" },
];

export function WordsTab({ ctx }: { ctx: TabContext }) {
  const stop = [ctx.options.extraStopWords ?? [], ctx.options.removedStopWords ?? []];
  const words = useStats<WordStats>(ctx.cache, statsKey("words", ctx.filter, ...stop), () => ctx.api.statsWords(ctx.filter, ctx.options));
  const emoji = useStats<EmojiStats>(ctx.cache, statsKey("emoji", ctx.filter), () => ctx.api.statsEmoji(ctx.filter));
  return (
    <TabBody result={words} isEmpty={(w) => w.people.every((p) => p.messages === 0)}>
      {(w) => (
        <>
          <Words w={w} ctx={ctx} />
          <EmojiSection result={emoji} ctx={ctx} />
        </>
      )}
    </TabBody>
  );
}

/** A row of buttons that picks one option. */
export function Segmented<T extends string | number>({ options, value, onChange }: { options: { id: T; label: string }[]; value: T; onChange: (id: T) => void }) {
  return (
    <div className="flex flex-wrap gap-1">
      {options.map((o) => (
        <button
          key={o.id}
          type="button"
          className={`rounded-md px-2 py-0.5 text-xs ${
            o.id === value ? "bg-indigo-600 text-white dark:bg-indigo-500" : "text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
          }`}
          onClick={() => onChange(o.id)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** A numbered list of records that open their message. */
export function RecordList({ items, onOpen }: { items: { key: string; label: ReactNode; detail: string; sortKey: number }[]; onOpen: (sortKey: number) => void }) {
  if (!items.length) return <p className="text-sm text-zinc-500">None in this period.</p>;
  return (
    <ol className="grid gap-1 text-sm">
      {items.map((item, i) => (
        <li key={item.key}>
          <button type="button" className="flex w-full items-center gap-3 rounded-lg px-2 py-1 text-left hover:bg-zinc-100 dark:hover:bg-zinc-800" onClick={() => onOpen(item.sortKey)}>
            <span className="w-4 text-zinc-400 tabular-nums">{i + 1}</span>
            <span className="min-w-0 flex-1 truncate">{item.label}</span>
            <span className="shrink-0 text-xs text-zinc-500">{item.detail}</span>
          </button>
        </li>
      ))}
    </ol>
  );
}

function Words({ w, ctx }: { w: WordStats; ctx: TabContext }) {
  const per = ctx.perThousand;
  const ids = w.people.map((p) => p.participantId);
  const names = ids.map((id) => nameOf(ctx.thread, id));
  const many = ids.length > 1;
  const series: BarSeries[] = ids.map((id, i) => ({ name: names[i], fill: seriesFill(id) }));
  const legend = many && <Legend items={ids.map((id, i) => ({ name: names[i], color: avatarColor(id) }))} />;
  const perNote = per ? "per 1,000 of each person's messages" : undefined;
  const [cloudOf, setCloudOf] = useState<number>(-1);
  const [grams, setGrams] = useState<"phrases" | "bigrams" | "trigrams">("phrases");
  const [draft, setDraft] = useState("");
  const [query, setQuery] = useState("");
  const chart = (word: string, opts?: { participantId?: number }) => {
    setDraft(word);
    setQuery(word);
    openWord(ctx, word, opts);
  };

  const cloudPerson = w.people[cloudOf];
  const cloud = cloudPerson
    ? { words: cloudPerson.topWords.map((t) => ({ word: t.word, total: t.count, byPerson: [t.count] })), people: [cloudPerson.participantId], names: [names[cloudOf]] }
    : { words: w.topWords, people: ids, names };
  const gramList: WordCount[] = w[grams];

  return (
    <>
      <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4">
        <StatCard label="Words" value={num(w.totalWords)} />
        <StatCard label="Different words" value={num(w.uniqueWords)} />
        {many && <StatCard label="Words everyone used" value={num(w.sharedWords)} hint="stop words aside" />}
        {w.people.map((p, i) => (
          <StatCard
            key={p.participantId}
            label={`Vocabulary diversity${many ? ` · ${names[i]}` : ""}`}
            value={p.diversity === null ? "–" : percent(p.diversity)}
            hint={w.sampleSize === null ? "needs at least 50 words" : p.diversity === null ? `fewer than ${num(w.sampleSize)} words` : `different words per ${num(w.sampleSize)}`}
          />
        ))}
      </div>

      <ChartCard title="Word cloud" note="stop words left out · click a word to chart it and list messages">
        {many && (
          <div className="mb-2">
            <Segmented options={[{ id: -1, label: "Everyone" }, ...names.map((name, i) => ({ id: i, label: name }))]} value={cloudOf} onChange={setCloudOf} />
          </div>
        )}
        {cloud.words.length ? (
          <WordCloud
            words={cloud.words}
            people={cloud.people}
            names={cloud.names}
            onSelect={(word) => chart(word, cloudPerson ? { participantId: cloudPerson.participantId } : undefined)}
          />
        ) : (
          <p className="text-sm text-zinc-500">No words in this period.</p>
        )}
      </ChartCard>

      <ChartCard title="Word over time">
        <form
          className="mb-3 flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            setQuery(draft.trim());
          }}
        >
          <input
            className="min-w-0 flex-1 rounded-md bg-zinc-100 px-2 py-1 text-sm outline-none focus:ring-2 focus:ring-indigo-500 dark:bg-zinc-800"
            placeholder="A word or a short phrase"
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
          />
          <button type="submit" className="rounded-md bg-indigo-600 px-3 py-1 text-sm font-medium text-white hover:bg-indigo-700 disabled:opacity-40" disabled={!draft.trim()}>
            Chart
          </button>
        </form>
        {query ? <Timeline ctx={ctx} query={query} ids={ids} names={names} /> : <p className="text-sm text-zinc-500">Type a word, or click one in the cloud, to see how often it was used each month.</p>}
      </ChartCard>

      <ChartCard title="Top words" note={perNote ?? "× hides a word from every word list"}>
        <div className="overflow-x-auto">
          <table className="w-full text-sm tabular-nums">
            <thead className="text-xs text-zinc-500">
              <tr className="text-right">
                <th className="w-8 py-1.5 text-left font-medium">#</th>
                <th className="py-1.5 pr-3 text-left font-medium">Word</th>
                {many && names.map((name, i) => <th key={ids[i]} className="max-w-32 truncate px-2 font-medium">{name}</th>)}
                <th className="px-2 font-medium">Total</th>
                <th className="w-6" />
              </tr>
            </thead>
            <tbody>
              {w.topWords.slice(0, TABLE_WORDS).map((c, i) => (
                <tr key={c.word} className="group border-t border-zinc-100 text-right dark:border-zinc-800/70">
                  <td className="py-1 text-left text-zinc-400">{i + 1}</td>
                  <td className="max-w-48 truncate py-1 pr-3 text-left">
                    <button type="button" className="hover:underline" title="Chart this word" onClick={() => chart(c.word)}>
                      {c.word}
                    </button>
                  </td>
                  {many && c.byPerson.map((v, p) => <td key={ids[p]} className="px-2">{num(scaled(v, w.people[p].messages, per))}</td>)}
                  <td className="px-2">{num(c.total)}</td>
                  <td>
                    <button type="button" className="rounded px-1 text-zinc-400 opacity-0 group-hover:opacity-100 hover:text-red-500" title={`Hide “${c.word}”`} onClick={() => hideWord(c.word)}>
                      ×
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </ChartCard>

      {many && (
        <ChartCard title="Distinctive words" note="used more than by everyone else, for their share of words">
          <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
            {w.people.map((p, i) => (
              <div key={p.participantId}>
                <p className="mb-1 flex items-center gap-2 text-sm font-medium">
                  <span className={`h-2.5 w-2.5 rounded-full ${avatarColor(p.participantId)}`} />
                  {names[i]}
                </p>
                {p.distinctive.length ? (
                  <ol className="text-sm">
                    {p.distinctive.slice(0, PERSON_DISTINCTIVE).map((d) => (
                      <li key={d.word} className="flex justify-between gap-2 py-0.5">
                        <button type="button" className="truncate hover:underline" onClick={() => chart(d.word, { participantId: p.participantId })}>
                          {d.word}
                        </button>
                        <span className="text-xs text-zinc-500 tabular-nums">{num(d.count)}</span>
                      </li>
                    ))}
                  </ol>
                ) : (
                  <p className="text-sm text-zinc-500">Nothing stands out yet.</p>
                )}
              </div>
            ))}
          </div>
        </ChartCard>
      )}

      {many && (
        <ChartCard title="Shared vocabulary" note={`${num(w.sharedWords)} words used by everyone`}>
          <div className="mb-3 flex flex-wrap gap-x-4 gap-y-1 text-xs text-zinc-500">
            {w.people.map((p, i) => (
              <span key={p.participantId}>
                {percent(p.sharedShare)} of {names[i]}'s words
              </span>
            ))}
          </div>
          <div className="flex flex-wrap gap-1.5">
            {w.shared.slice(0, SHARED_SHOWN).map((c) => (
              <button
                key={c.word}
                type="button"
                className="rounded-full bg-zinc-100 px-2 py-0.5 text-sm hover:bg-zinc-200 dark:bg-zinc-800 dark:hover:bg-zinc-700"
                title={c.byPerson.map((v, p) => `${names[p]}: ${num(v)}`).join("\n")}
                onClick={() => chart(c.word)}
              >
                {c.word}
              </button>
            ))}
          </div>
        </ChartCard>
      )}

      <ChartCard title="Phrases" note={grams === "phrases" ? "three to six words, used at least three times" : "repeated within single messages"}>
        <div className="mb-2">
          <Segmented
            options={[
              { id: "phrases", label: "Phrases" },
              { id: "bigrams", label: "Two words" },
              { id: "trigrams", label: "Three words" },
            ]}
            value={grams}
            onChange={setGrams}
          />
        </div>
        {gramList.length ? (
          <RankBars rows={gramList.slice(0, RANKED_PHRASES).map((g) => ({ label: g.word, values: g.byPerson }))} series={series} labelWidth={180} onSelect={(i) => chart(gramList[i].word)} />
        ) : (
          <p className="text-sm text-zinc-500">No repeated phrases in this period.</p>
        )}
        {legend}
      </ChartCard>

      <ChartCard title="Kinds of words" note={perNote}>
        <div className="overflow-x-auto">
          <table className="w-full text-sm tabular-nums">
            <thead className="text-xs text-zinc-500">
              <tr className="text-right">
                <th className="py-1.5 pr-3 text-left font-medium">Kind</th>
                {many && names.map((name, i) => <th key={ids[i]} className="max-w-32 truncate px-2 font-medium">{name}</th>)}
                <th className="px-2 font-medium">Total</th>
                <th className="pl-3 text-left font-medium">Most used</th>
              </tr>
            </thead>
            <tbody>
              {w.categories.map((c) => (
                <tr key={c.category} className="border-t border-zinc-100 text-right dark:border-zinc-800/70">
                  <td className="py-1 pr-3 text-left">
                    <button
                      type="button"
                      className="hover:underline"
                      disabled={c.total === 0}
                      onClick={() => ctx.drill({ kind: "category", category: c.category }, CATEGORY_LABELS[c.category])}
                    >
                      {CATEGORY_LABELS[c.category]}
                    </button>
                  </td>
                  {many && c.byPerson.map((v, p) => <td key={ids[p]} className="px-2">{num(scaled(v, w.people[p].messages, per))}</td>)}
                  <td className="px-2">{num(c.total)}</td>
                  <td className="max-w-64 truncate pl-3 text-left text-zinc-500">{c.topTerms.slice(0, 5).map((t) => t.word).join(", ") || "–"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </ChartCard>

      <div className="grid gap-4 lg:grid-cols-2">
        <ChartCard title="Longest words" note="click to open">
          <RecordList
            items={w.longestWords.map((r) => ({
              key: r.word,
              label: r.word,
              detail: `${r.length} letters · ${many ? `${nameOf(ctx.thread, r.participantId)} · ` : ""}${num(r.uses)}×`,
              sortKey: r.sortKey,
            }))}
            onOpen={ctx.onOpenMessage}
          />
        </ChartCard>
        <ChartCard title="Most repeated in one message" note="click to open">
          <RecordList
            items={w.mostRepeated.map((r) => ({
              key: `${r.sortKey}`,
              label: r.word,
              detail: `${r.count}× · ${nameOf(ctx.thread, r.participantId)}`,
              sortKey: r.sortKey,
            }))}
            onOpen={ctx.onOpenMessage}
          />
        </ChartCard>
      </div>

      <ChartCard title="Capital letters" note="share of messages with letters that have case · click a bar to list messages">
        <BarChart
          groups={CASES.map((k) => ({
            label: k.label,
            values: w.people.map((p) => {
              const c = p.capitalization;
              const all = c.lowercase + c.capitalized + c.allCaps + c.mixed;
              return all ? (c[k.key] / all) * 100 : 0;
            }),
          }))}
          series={series}
          format={(v) => `${num(v)}%`}
          labelWidth={110}
          onSelect={(i) => ctx.drill({ kind: "capitalization", pattern: CASES[i].pattern }, CASES[i].label)}
        />
        {legend}
      </ChartCard>
    </>
  );
}

function Timeline({ ctx, query, ids, names }: { ctx: TabContext; query: string; ids: number[]; names: string[] }) {
  const result = useStats<WordTimeline>(ctx.cache, statsKey("wordTimeline", ctx.filter, query), () => ctx.api.statsWordTimeline(ctx.filter, query));
  const t = result.data;
  if (result.error) return <p className="text-sm text-red-500">{result.error}</p>;
  if (!t) return <p className="py-6 text-center text-sm text-zinc-500">Counting...</p>;
  if (!t.query.length) return <p className="text-sm text-zinc-500">There are no words to look for in “{query}”.</p>;
  const many = ids.length > 1;
  const lines = many
    ? ids.map((id, i) => ({ name: names[i], values: t.months.map((m) => m.byPerson[i] ?? 0), stroke: seriesStroke(id), fill: seriesFill(id), text: seriesText(id) }))
    : [];
  return (
    <div className={`transition-opacity ${result.loading ? "opacity-60" : ""}`}>
      <p className="mb-2 text-xs text-zinc-500">
        “{t.query.join(" ")}” {num(t.total)} times
        {names.length > 1 && ` · ${t.byPerson.map((v, i) => `${names[i]} ${num(v)}`).join(" · ")}`}
      </p>
      {t.months.length > 1 ? (
        <>
          <LineChart
            values={t.months.map((m) => m.total)}
            lines={lines}
            label={(i) => formatMonthIndex(t.months[i].month)}
            onSelect={(i) => {
              const month = t.months[i];
              if (month.total === 0) return;
              const phrase = t.query.length > 1;
              const label = t.query.join(" ");
              ctx.drill(
                phrase ? { kind: "phrase", phrase: label } : { kind: "word", word: label },
                `“${label}” · ${formatMonthIndex(month.month)}`,
                { filter: monthFilter(ctx.filter, month.month), terms: t.query },
              );
            }}
          />
          {many && <Legend items={[{ name: "Total", color: "bg-zinc-700 dark:bg-zinc-200" }, ...ids.map((id, i) => ({ name: names[i], color: avatarColor(id) }))]} />}
        </>
      ) : (
        <p className="text-sm text-zinc-500">The period covers a single month.</p>
      )}
    </div>
  );
}
