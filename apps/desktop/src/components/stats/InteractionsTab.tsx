// SPDX-License-Identifier: AGPL-3.0-or-later

import type { InteractionStats, Response, ResponseBucket, Run } from "../../api";
import { avatarColor, formatDayNumber, formatDuration, formatHour, seriesFill } from "../../lib/format";
import { BarChart, Legend, TOTAL_FILL, type BarMarker, type BarSeries } from "./charts/BarChart";
import { ChartCard, StatCard } from "./charts/StatCard";
import { CompareSection } from "./CompareSection";
import { nameOf, num, percent, scaled, TabBody, type TabContext } from "./common";
import { statsKey, useStats } from "./useStats";

/** Compact minutes for axis labels: 45m, 6h, 1d 2h. */
function short(minutes: number): string {
  if (minutes < 60) return `${minutes}m`;
  if (minutes < 1440 && minutes % 60 === 0) return `${minutes / 60}h`;
  return formatDuration(minutes);
}

const bucketLabel = (b: ResponseBucket) => (b.max === 0 ? "<1m" : b.min === b.max ? short(b.min) : `${short(b.min)}–${short(b.max)}`);
const bucketTitle = (b: ResponseBucket) => (b.max === 0 ? "under 1 min" : b.min === b.max ? formatDuration(b.min) : `${formatDuration(b.min)} – ${formatDuration(b.max)}`);
const minutes = (value: number | null) => (value === null ? "–" : formatDuration(Math.round(value)));

/** Where `value` minutes falls on the histogram, as a fractional bucket index. */
function bucketPosition(buckets: ResponseBucket[], value: number): number {
  const i = buckets.findIndex((b) => value < b.max + 1);
  if (i < 0) return buckets.length;
  const b = buckets[i];
  return i + Math.min(1, Math.max(0, (value - b.min) / (b.max - b.min + 1)));
}

export function InteractionsTab({ ctx }: { ctx: TabContext }) {
  const { sessionGapMin, responseMaxMin, responseExcludeKinds } = ctx.options;
  const result = useStats<InteractionStats>(ctx.cache, statsKey("interactions", ctx.filter, sessionGapMin, responseMaxMin, responseExcludeKinds), () =>
    ctx.api.statsInteractions(ctx.filter, ctx.options),
  );
  return (
    <TabBody result={result} isEmpty={(i) => i.people.every((p) => p.messages === 0)}>
      {(i) => <Interactions i={i} ctx={ctx} />}
    </TabBody>
  );
}

function Interactions({ i, ctx }: { i: InteractionStats; ctx: TabContext }) {
  const per = ctx.perThousand;
  const open = ctx.onOpenMessage;
  const name = (id: number) => nameOf(ctx.thread, id);
  const series: BarSeries[] = i.people.map((p) => ({ name: name(p.participantId), fill: seriesFill(p.participantId) }));
  const legend = i.people.length > 1 && <Legend items={i.people.map((p) => ({ name: name(p.participantId), color: avatarColor(p.participantId) }))} />;
  const perNote = per ? "per 1,000 of each person's messages" : undefined;
  const { responses: r } = i;
  const markers: BarMarker[] = r.count
    ? [
        { at: bucketPosition(i.histogram, r.avgMinutes), label: `average ${minutes(r.avgMinutes)}` },
        ...(r.medianMinutes !== null ? [{ at: bucketPosition(i.histogram, r.medianMinutes), label: `median ${minutes(r.medianMinutes)}` }] : []),
      ]
    : [];
  const replyHint = (x: Response | null) => (x ? `${name(x.participantId)} · ${formatDayNumber(Math.floor(x.minute / 1440))}` : undefined);
  const runHint = (x: Run | null) => (x ? `${name(x.participantId)} · ${num(x.messages)} messages · ${formatDayNumber(Math.floor(x.startMinute / 1440))}` : undefined);

  return (
    <>
      <section>
        <h3 className="mb-2 flex items-baseline gap-2 text-sm font-semibold">
          Response times
          <span className="text-xs font-normal text-zinc-500">a reply counts within {formatDuration(i.responseMaxMin)} of the message before it</span>
        </h3>
        <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-5">
          <StatCard label="Replies" value={num(r.count)} />
          <StatCard label="Average" value={minutes(r.count ? r.avgMinutes : null)} />
          <StatCard label="Median" value={minutes(r.medianMinutes)} />
          <StatCard label="Fastest" value={r.fastest ? formatDuration(r.fastest.minutes) : "–"} hint={replyHint(r.fastest)} onClick={r.fastest ? () => open(r.fastest!.sortKey) : undefined} />
          <StatCard label="Slowest" value={r.slowest ? formatDuration(r.slowest.minutes) : "–"} hint={replyHint(r.slowest)} onClick={r.slowest ? () => open(r.slowest!.sortKey) : undefined} />
        </div>
      </section>

      <div className="grid gap-4 lg:grid-cols-2">
        <ChartCard title="How long replies take" note="click a bucket to list those replies">
          <BarChart
            groups={i.histogram.map((b) => ({ label: bucketLabel(b), values: b.byPerson, title: bucketTitle(b) }))}
            series={series}
            labelWidth={44}
            markers={markers}
            onSelect={(idx) => {
              const b = i.histogram[idx];
              if (b.total > 0) ctx.drill({ kind: "responseBucket", min: b.min, max: b.max }, `Replies · ${bucketTitle(b)}`);
            }}
          />
          {legend}
        </ChartCard>
        <ChartCard title="Average reply time by hour" note="hour of the message being answered · click a bar to list replies">
          <BarChart
            groups={i.byHour.map((h, hour) => ({ label: formatHour(hour), values: [h.avgMinutes], title: `${formatHour(hour)} · ${num(h.count)} replies · median ${minutes(h.medianMinutes)}` }))}
            series={[{ name: "Average", fill: TOTAL_FILL }]}
            format={(v) => short(Math.round(v))}
            onSelect={(hour) => i.byHour[hour].count > 0 && ctx.drill({ kind: "responseHour", hour }, `Replies to ${formatHour(hour)}`)}
          />
        </ChartCard>
      </div>

      <ChartCard title="Replies per person">
        <div className="overflow-x-auto">
          <table className="w-full text-sm tabular-nums">
            <thead className="text-xs text-zinc-500">
              <tr className="text-right">
                <th className="py-1.5 pr-3 text-left font-medium">Person</th>
                <th className="px-2 font-medium">Replies</th>
                <th className="px-2 font-medium">Average</th>
                <th className="px-2 font-medium">Median</th>
                <th className="px-2 font-medium">Fastest</th>
                <th className="pl-2 font-medium">Slowest</th>
              </tr>
            </thead>
            <tbody>
              {i.people.map((p) => (
                <tr key={p.participantId} className="border-t border-zinc-100 text-right dark:border-zinc-800/70">
                  <td className="max-w-48 truncate py-1.5 pr-3 text-left">{name(p.participantId)}</td>
                  <td className="px-2">{num(p.responses.count)}</td>
                  <td className="px-2">{minutes(p.responses.count ? p.responses.avgMinutes : null)}</td>
                  <td className="px-2">{minutes(p.responses.medianMinutes)}</td>
                  <td className="px-2">{p.responses.fastest ? formatDuration(p.responses.fastest.minutes) : "–"}</td>
                  <td className="pl-2">{p.responses.slowest ? formatDuration(p.responses.slowest.minutes) : "–"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </ChartCard>

      <section>
        <h3 className="mb-2 flex items-baseline gap-2 text-sm font-semibold">
          Turn-taking
          <span className="text-xs font-normal text-zinc-500">
            a new conversation starts after {formatDuration(ctx.options.sessionGapMin)} of silence
          </span>
        </h3>
        <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4">
          <StatCard label="Conversations" value={num(i.sessions)} />
          <StatCard label="Most messages in a row" value={i.longestRun ? num(i.longestRun.messages) : "–"} hint={runHint(i.longestRun)} onClick={i.longestRun ? () => open(i.longestRun!.firstSortKey) : undefined} />
          <StatCard
            label="Longest solo streak"
            value={i.longestStreak ? formatDuration(i.longestStreak.minutes) : "–"}
            hint={runHint(i.longestStreak)}
            onClick={i.longestStreak ? () => open(i.longestStreak!.firstSortKey) : undefined}
          />
          <StatCard label="Long reply" value={`> ${num(i.longReplyWords)} words`} hint="longer than 90% of replies" />
        </div>
      </section>

      <div className="grid gap-4 lg:grid-cols-2">
        <ChartCard title="Who starts and ends conversations" note="click a bar to list those messages">
          <BarChart
            groups={[
              { label: "Started", values: i.people.map((p) => p.initiated) },
              { label: "Ended", values: i.people.map((p) => p.ended) },
            ]}
            series={series}
            format={(v) => num(v)}
            onSelect={(i) => ctx.drill({ kind: "sessionEdge", edge: i === 0 ? "start" : "end" }, i === 0 ? "Started conversations" : "Ended conversations")}
          />
          {legend}
        </ChartCard>
        <ChartCard title="Double texts, questions and reply length" note={per ? `${perNote} · click a bar to list messages` : "click a bar to list messages"}>
          <BarChart
            groups={[
              { label: "Double texts", values: i.people.map((p) => scaled(p.doubleTexts, p.messages, per)) },
              { label: "Questions", values: i.people.map((p) => scaled(p.questions, p.messages, per)) },
              { label: "Short replies", values: i.people.map((p) => scaled(p.shortReplies, p.messages, per)) },
              { label: "Long replies", values: i.people.map((p) => scaled(p.longReplies, p.messages, per)) },
            ]}
            series={series}
            labelWidth={70}
            format={(v) => num(v)}
            onSelect={(index) => {
              const open = [
                () => ctx.drill({ kind: "doubleTexts" }, "Double texts"),
                () => ctx.drill({ kind: "questions" }, "Questions"),
                () => ctx.drill({ kind: "replyLength", length: "short" }, "Short replies"),
                () => ctx.drill({ kind: "replyLength", length: "long" }, "Long replies"),
              ][index];
              open();
            }}
          />
          {legend}
        </ChartCard>
      </div>

      <ChartCard title="Turn-taking per person" note={perNote}>
        <div className="overflow-x-auto">
          <table className="w-full text-sm tabular-nums">
            <thead className="text-xs text-zinc-500">
              <tr className="text-right">
                <th className="py-1.5 pr-3 text-left font-medium">Person</th>
                <th className="px-2 font-medium">Sent</th>
                <th className="px-2 font-medium">Received</th>
                <th className="px-2 font-medium" title="Messages sent per message received">
                  Sent / received
                </th>
                <th className="px-2 font-medium">Started</th>
                <th className="px-2 font-medium">Ended</th>
                <th className="px-2 font-medium" title="Messages per turn">
                  Avg turn
                </th>
                <th className="px-2 font-medium" title="Turns of two or more messages">
                  Double texts
                </th>
                <th className="px-2 font-medium" title="Messages sent right after one's own">
                  In a row
                </th>
                <th className="px-2 font-medium">Questions</th>
                <th className="px-2 font-medium" title="Replies of one to three words">
                  Short replies
                </th>
                <th className="pl-2 font-medium" title={`Replies over ${num(i.longReplyWords)} words`}>
                  Long replies
                </th>
              </tr>
            </thead>
            <tbody>
              {i.people.map((p) => {
                const who = name(p.participantId);
                return (
                <tr key={p.participantId} className="border-t border-zinc-100 text-right dark:border-zinc-800/70">
                  <td className="max-w-48 truncate py-1.5 pr-3 text-left">{who}</td>
                  <td className="px-2">
                    {p.messages > 0 ? (
                      <button type="button" className="hover:underline" onClick={() => ctx.drill({ kind: "messages" }, `Sent · ${who}`, { participantId: p.participantId })}>
                        {num(p.messages)}
                      </button>
                    ) : (
                      num(p.messages)
                    )}
                  </td>
                  <td className="px-2">{num(p.received)}</td>
                  <td className="px-2">{num(p.sentReceivedRatio, 2)}</td>
                  <td className="px-2" title={`${percent(p.initiationShare)} of conversations`}>
                    {p.initiated > 0 ? (
                      <button type="button" className="hover:underline" onClick={() => ctx.drill({ kind: "sessionEdge", edge: "start" }, `Started · ${who}`, { participantId: p.participantId })}>
                        {num(p.initiated)}
                      </button>
                    ) : (
                      num(p.initiated)
                    )}
                  </td>
                  <td className="px-2">
                    {p.ended > 0 ? (
                      <button type="button" className="hover:underline" onClick={() => ctx.drill({ kind: "sessionEdge", edge: "end" }, `Ended · ${who}`, { participantId: p.participantId })}>
                        {num(p.ended)}
                      </button>
                    ) : (
                      num(p.ended)
                    )}
                  </td>
                  <td className="px-2">{num(p.avgRun)}</td>
                  <td className="px-2" title={`${percent(p.doubleTextShare)} of turns`}>
                    {p.doubleTexts > 0 ? (
                      <button type="button" className="hover:underline" onClick={() => ctx.drill({ kind: "doubleTexts" }, `Double texts · ${who}`, { participantId: p.participantId })}>
                        {num(scaled(p.doubleTexts, p.messages, per))}
                      </button>
                    ) : (
                      num(scaled(p.doubleTexts, p.messages, per))
                    )}
                  </td>
                  <td className="px-2">{num(scaled(p.consecutive, p.messages, per))}</td>
                  <td className="px-2" title={`${percent(p.questionShare)} of messages`}>
                    {p.questions > 0 ? (
                      <button type="button" className="hover:underline" onClick={() => ctx.drill({ kind: "questions" }, `Questions · ${who}`, { participantId: p.participantId })}>
                        {num(scaled(p.questions, p.messages, per))}
                      </button>
                    ) : (
                      num(scaled(p.questions, p.messages, per))
                    )}
                  </td>
                  <td className="px-2">
                    {p.shortReplies > 0 ? (
                      <button type="button" className="hover:underline" onClick={() => ctx.drill({ kind: "replyLength", length: "short" }, `Short replies · ${who}`, { participantId: p.participantId })}>
                        {num(scaled(p.shortReplies, p.messages, per))}
                      </button>
                    ) : (
                      num(scaled(p.shortReplies, p.messages, per))
                    )}
                  </td>
                  <td className="pl-2">
                    {p.longReplies > 0 ? (
                      <button type="button" className="hover:underline" onClick={() => ctx.drill({ kind: "replyLength", length: "long" }, `Long replies · ${who}`, { participantId: p.participantId })}>
                        {num(scaled(p.longReplies, p.messages, per))}
                      </button>
                    ) : (
                      num(scaled(p.longReplies, p.messages, per))
                    )}
                  </td>
                </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </ChartCard>

      {i.people.length > 1 && <CompareSection ctx={ctx} />}
    </>
  );
}
