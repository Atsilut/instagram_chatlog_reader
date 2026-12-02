// SPDX-License-Identifier: AGPL-3.0-or-later

import type { ReactNode } from "react";
import type { DayRecord, MessageRecord, RecordStats, Response, Run, StatsFilter } from "../../api";
import { civilDayRange, dayNumber, formatDayNumber, formatDuration, formatMonthIndex } from "../../lib/format";
import { StatCard } from "./charts/StatCard";
import { nameOf, num, TabBody, type TabContext } from "./common";
import { statsKey, useStats } from "./useStats";

/** The part of `base` that falls on one civil day in the selected timezone. */
function limitToDay(base: StatsFilter, day: number): StatsFilter {
  const { fromMinute: from, toMinute: to } = civilDayRange(day);
  return {
    ...base,
    fromMinute: Math.max(base.fromMinute ?? from, from),
    toMinute: Math.min(base.toMinute ?? to, to),
  };
}

export function RecordsTab({ ctx }: { ctx: TabContext }) {
  const result = useStats<RecordStats>(ctx.cache, statsKey("records", ctx.filter, ctx.options), () => ctx.api.statsRecords(ctx.filter, ctx.options));
  return (
    <TabBody result={result} isEmpty={(r) => r.mostMessagesDay === null}>
      {(r) => <Records r={r} ctx={ctx} />}
    </TabBody>
  );
}

function Group({ title, note, children }: { title: string; note?: string; children: ReactNode }) {
  return (
    <section>
      <h3 className="mb-2 flex items-baseline gap-2 text-sm font-semibold">
        {title}
        {note && <span className="text-xs font-normal text-zinc-500">{note}</span>}
      </h3>
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3">{children}</div>
    </section>
  );
}

function Records({ r, ctx }: { r: RecordStats; ctx: TabContext }) {
  const open = ctx.onOpenMessage;
  const name = (id: number) => nameOf(ctx.thread, id);
  const onOpen = (sortKey: number | undefined) => (sortKey === undefined ? undefined : () => open(sortKey));

  const message = (label: string, m: MessageRecord | null, value: (m: MessageRecord) => string) => (
    <StatCard label={label} value={m ? value(m) : "–"} hint={m ? `${name(m.participantId)} · ${formatDayNumber(dayNumber(m.minute))} · “${m.preview}”` : undefined} onClick={onOpen(m?.sortKey)} />
  );
  const day = (label: string, d: DayRecord | null, unit: string) => (
    <StatCard
      label={label}
      value={d ? `${num(d.value)} ${unit}` : "–"}
      hint={d ? formatDayNumber(d.day) : undefined}
      onClick={d ? () => ctx.drill({ kind: "day", day: d.day }, `${label} · ${formatDayNumber(d.day)}`) : undefined}
    />
  );
  const reply = (label: string, x: Response | null) => (
    <StatCard
      label={label}
      value={x ? formatDuration(x.minutes) : "–"}
      hint={x ? `${name(x.participantId)} to ${name(x.toParticipantId)} · ${formatDayNumber(dayNumber(x.minute))}` : undefined}
      onClick={onOpen(x?.sortKey)}
    />
  );
  const run = (label: string, x: Run | null, value: (x: Run) => string, detail: (x: Run) => string) => (
    <StatCard label={label} value={x ? value(x) : "–"} hint={x ? `${name(x.participantId)} · ${detail(x)} · ${formatDayNumber(dayNumber(x.startMinute))}` : undefined} onClick={onOpen(x?.firstSortKey)} />
  );
  const { longestConversation: conv, longestSilence: silence, topWordDay: word, mostActiveMonth: month, mostActiveYear: year } = r;

  return (
    <>
      <Group title="Messages" note="click a record to open it in the chat">
        {message("Longest message", r.longestMessage, (m) => `${num(m.value)} chars`)}
        {message("Shortest message", r.shortestMessage, (m) => `${num(m.value)} ${m.value === 1 ? "char" : "chars"}`)}
        {message("Most emoji in a message", r.mostEmojiMessage, (m) => `${num(m.value)} emoji`)}
      </Group>

      <Group title="Days and periods" note="click a record to list its messages">
        {day("Most messages in a day", r.mostMessagesDay, "messages")}
        {day("Most words in a day", r.mostWordsDay, "words")}
        {day("Most media in a day", r.mostMediaDay, "attachments")}
        <StatCard
          label="Most used word in a day"
          value={word ? `“${word.word}”` : "–"}
          hint={word ? `${num(word.count)} times · ${formatDayNumber(word.day)}` : undefined}
          onClick={
            word
              ? () =>
                  ctx.drill({ kind: "word", word: word.word }, `“${word.word}” · ${formatDayNumber(word.day)}`, {
                    filter: limitToDay(ctx.filter, word.day),
                    terms: [word.word],
                  })
              : undefined
          }
        />
        <StatCard
          label="Most active month"
          value={month ? formatMonthIndex(month.period) : "–"}
          hint={month ? `${num(month.value)} messages` : undefined}
          onClick={month ? () => ctx.drill({ kind: "month", month: month.period }, formatMonthIndex(month.period)) : undefined}
        />
        <StatCard
          label="Most active year"
          value={year ? String(year.period) : "–"}
          hint={year ? `${num(year.value)} messages` : undefined}
          onClick={year ? () => ctx.drill({ kind: "year", year: year.period }, String(year.period)) : undefined}
        />
      </Group>

      <Group title="Conversations" note={`a new one starts after ${formatDuration(ctx.options.sessionGapMin)} of silence`}>
        <StatCard
          label="Longest conversation"
          value={conv ? formatDuration(conv.minutes) : "–"}
          hint={conv ? `${num(conv.messages)} messages · ${formatDayNumber(dayNumber(conv.startMinute))}` : undefined}
          onClick={
            conv
              ? () =>
                  ctx.drill(
                    { kind: "session", firstSortKey: conv.firstSortKey, lastSortKey: conv.lastSortKey },
                    `Longest conversation · ${formatDayNumber(dayNumber(conv.startMinute))}`,
                  )
              : undefined
          }
        />
        <StatCard
          label="Longest silence"
          value={silence ? formatDuration(silence.minutes) : "–"}
          hint={silence ? `${formatDayNumber(dayNumber(silence.fromMinute))} – ${formatDayNumber(dayNumber(silence.toMinute))}` : undefined}
          onClick={onOpen(silence?.afterSortKey)}
        />
        {run("Most consecutive messages", r.mostConsecutive, (x) => `${num(x.messages)} messages`, (x) => `over ${formatDuration(x.minutes)}`)}
        {run("Longest message streak", r.longestStreak, (x) => formatDuration(x.minutes), (x) => `${num(x.messages)} messages`)}
      </Group>

      <Group title="Replies" note={`within ${formatDuration(ctx.options.responseMaxMin ?? 360)} of the message before`}>
        {reply("Fastest reply", r.fastestResponse)}
        {reply("Slowest reply", r.slowestResponse)}
      </Group>
    </>
  );
}
