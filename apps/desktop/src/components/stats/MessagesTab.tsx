// SPDX-License-Identifier: AGPL-3.0-or-later

import type { Bucket, MediaCounts, OverviewStats } from "../../api";
import { avatarColor, seriesFill } from "../../lib/format";
import { BarChart, Legend, type BarSeries } from "./charts/BarChart";
import { ChartCard } from "./charts/StatCard";
import { nameOf, num, scaled, TabBody, type TabContext } from "./common";
import { useOverview } from "./OverviewTab";

const MEDIA_TYPES: { key: keyof MediaCounts; label: string }[] = [
  { key: "photo", label: "Photos" },
  { key: "video", label: "Videos" },
  { key: "audio", label: "Voice" },
  { key: "gif", label: "GIFs" },
  { key: "file", label: "Files" },
  { key: "share", label: "Shared posts" },
];

const bucketLabel = (b: Bucket) => (b.max === null ? `${b.min}+` : b.min === b.max ? `${b.min}` : `${b.min}–${b.max}`);

export function MessagesTab({ ctx }: { ctx: TabContext }) {
  const result = useOverview(ctx);
  return (
    <TabBody result={result} isEmpty={(o) => o.total.messages === 0}>
      {(o) => <Messages o={o} ctx={ctx} />}
    </TabBody>
  );
}

function Messages({ o, ctx }: { o: OverviewStats; ctx: TabContext }) {
  const per = ctx.perThousand;
  const series: BarSeries[] = o.people.map((p) => ({ name: nameOf(ctx.thread, p.participantId), fill: seriesFill(p.participantId) }));
  const legend = o.people.length > 1 && <Legend items={o.people.map((p) => ({ name: nameOf(ctx.thread, p.participantId), color: avatarColor(p.participantId) }))} />;
  const perNote = per ? "per 1,000 of each person's messages" : undefined;

  return (
    <>
      <ChartCard title="Per person" note={perNote}>
        <div className="overflow-x-auto">
          <table className="w-full text-sm tabular-nums">
            <thead className="text-xs text-zinc-500">
              <tr className="text-right">
                <th className="py-1.5 pr-3 text-left font-medium">Person</th>
                <th className="px-2 font-medium">Messages</th>
                <th className="px-2 font-medium">Text messages</th>
                <th className="px-2 font-medium">Words</th>
                <th className="px-2 font-medium">Characters</th>
                <th className="px-2 font-medium">Avg length</th>
                <th className="px-2 font-medium">Avg words</th>
                <th className="px-2 font-medium">Media</th>
                <th className="px-2 font-medium">Links</th>
                <th className="pl-2 font-medium">Likes</th>
              </tr>
            </thead>
            <tbody>
              {o.people.map((p) => (
                <tr key={p.participantId} className="border-t border-zinc-100 text-right dark:border-zinc-800/70">
                  <td className="max-w-48 truncate py-1.5 pr-3 text-left">{nameOf(ctx.thread, p.participantId)}</td>
                  <td className="px-2">{num(p.messages)}</td>
                  <td className="px-2">{num(p.textMessages)}</td>
                  <td className="px-2">{num(scaled(p.words, p.messages, per))}</td>
                  <td className="px-2">{num(p.characters)}</td>
                  <td className="px-2">{num(p.avgChars)}</td>
                  <td className="px-2">{num(p.avgWords)}</td>
                  <td className="px-2">{num(scaled(p.mediaTotal, p.messages, per))}</td>
                  <td className="px-2">{num(scaled(p.links, p.messages, per))}</td>
                  <td className="pl-2">{num(scaled(p.likes, p.messages, per))}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </ChartCard>

      <div className="grid gap-4 lg:grid-cols-2">
        <ChartCard title="Message length" note="characters per text message · click a bar to list messages">
          <BarChart
            groups={o.lengthHistogram.map((b) => ({ label: bucketLabel(b), values: b.byPerson, title: `${bucketLabel(b)} characters` }))}
            series={series}
            onSelect={(i) => {
              const b = o.lengthHistogram[i];
              if (b.total > 0) ctx.drill({ kind: "lengthBucket", min: b.min, max: b.max }, `${bucketLabel(b)} characters`);
            }}
          />
          {legend}
        </ChartCard>
        <ChartCard title="Words per message" note="click a bar to list messages">
          <BarChart
            groups={o.wordsHistogram.map((b) => ({ label: bucketLabel(b), values: b.byPerson, title: `${bucketLabel(b)} words` }))}
            series={series}
            onSelect={(i) => {
              const b = o.wordsHistogram[i];
              if (b.total > 0) ctx.drill({ kind: "wordBucket", min: b.min, max: b.max }, `${bucketLabel(b)} words`);
            }}
          />
          {legend}
        </ChartCard>
      </div>

      <ChartCard title="Media by type" note={perNote}>
        <BarChart
          groups={MEDIA_TYPES.map((m) => ({ label: m.label, values: o.people.map((p) => scaled(p.media[m.key], p.messages, per)) }))}
          series={series}
          format={(v) => num(v)}
        />
        {legend}
      </ChartCard>
    </>
  );
}
