// SPDX-License-Identifier: AGPL-3.0-or-later

import { useMemo, useState } from "react";
import { Virtuoso } from "react-virtuoso";
import type { ComparisonStats, SessionList, SessionSummary, StatsFilter } from "../../api";
import { avatarColor, formatDayNumber, formatDuration, formatStamp } from "../../lib/format";
import { ComparisonTable } from "./ComparisonTable";
import { Segmented } from "./WordsTab";
import { nameOf, num, type TabContext } from "./common";
import { statsKey, useStats } from "./useStats";

type Sort = "newest" | "longest" | "messages";

interface Props {
  ctx: TabContext;
}

/** Pick two conversations from the session list and compare them. */
export function SessionCompare({ ctx }: Props) {
  const { sessionGapMin } = ctx.options;
  const result = useStats<SessionList>(ctx.cache, statsKey("sessions", ctx.filter, sessionGapMin), () =>
    ctx.api.statsSessions(ctx.filter, ctx.options),
  );
  const [sort, setSort] = useState<Sort>("newest");
  const [a, setA] = useState<SessionSummary | null>(null);
  const [b, setB] = useState<SessionSummary | null>(null);

  if (result.error) return <p className="text-sm text-red-500">{result.error}</p>;
  if (!result.data) return <p className="py-16 text-center text-sm text-zinc-500">Listing conversations...</p>;
  if (result.data.sessions.length === 0) {
    return <p className="py-16 text-center text-sm text-zinc-500">No conversations in this period.</p>;
  }

  return (
    <div className={`flex flex-col gap-4 transition-opacity ${result.loading ? "opacity-60" : ""}`}>
      <Sessions
        ctx={ctx}
        list={result.data}
        sort={sort}
        onSort={setSort}
        a={a}
        b={b}
        onA={setA}
        onB={setB}
      />
      {a && b ? (
        <SessionPair ctx={ctx} a={a} b={b} />
      ) : (
        <p className="text-sm text-zinc-500">Choose two conversations with Set as A and Set as B to compare them.</p>
      )}
    </div>
  );
}

function Sessions({
  ctx,
  list,
  sort,
  onSort,
  a,
  b,
  onA,
  onB,
}: {
  ctx: TabContext;
  list: SessionList;
  sort: Sort;
  onSort: (s: Sort) => void;
  a: SessionSummary | null;
  b: SessionSummary | null;
  onA: (s: SessionSummary) => void;
  onB: (s: SessionSummary) => void;
}) {
  const sessions = useMemo(() => {
    const copy = [...list.sessions];
    if (sort === "newest") copy.reverse();
    else if (sort === "longest") copy.sort((x, y) => y.minutes - x.minutes || y.startMinute - x.startMinute);
    else copy.sort((x, y) => y.messages - x.messages || y.startMinute - x.startMinute);
    return copy;
  }, [list.sessions, sort]);

  const keyOf = (s: SessionSummary) => s.firstSortKey;
  const isA = (s: SessionSummary) => a !== null && keyOf(a) === keyOf(s);
  const isB = (s: SessionSummary) => b !== null && keyOf(b) === keyOf(s);

  return (
    <ChartLike>
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <h3 className="text-sm font-semibold">
          Conversations <span className="font-normal text-zinc-500">· {num(list.sessions.length)}</span>
        </h3>
        <Segmented
          options={[
            { id: "newest", label: "Newest" },
            { id: "longest", label: "Longest" },
            { id: "messages", label: "Most messages" },
          ]}
          value={sort}
          onChange={onSort}
        />
      </div>
      <div className="h-[360px] overflow-hidden rounded-lg border border-zinc-100 dark:border-zinc-800">
        <Virtuoso
          style={{ height: "100%" }}
          totalCount={sessions.length}
          itemContent={(index) => {
            const s = sessions[index];
            return (
              <SessionRow
                ctx={ctx}
                session={s}
                people={list.people}
                markA={isA(s)}
                markB={isB(s)}
                onA={() => onA(s)}
                onB={() => onB(s)}
                onShow={() =>
                  ctx.drill(
                    { kind: "session", firstSortKey: s.firstSortKey, lastSortKey: s.lastSortKey },
                    `Conversation · ${formatDayNumber(Math.floor(s.startMinute / 1440))}`,
                  )
                }
              />
            );
          }}
        />
      </div>
    </ChartLike>
  );
}

function SessionRow({
  ctx,
  session: s,
  people,
  markA,
  markB,
  onA,
  onB,
  onShow,
}: {
  ctx: TabContext;
  session: SessionSummary;
  people: number[];
  markA: boolean;
  markB: boolean;
  onA: () => void;
  onB: () => void;
  onShow: () => void;
}) {
  const total = Math.max(1, s.byPerson.reduce((sum, n) => sum + n, 0));
  const button =
    "rounded-md px-2 py-0.5 text-[11px] font-medium text-indigo-600 hover:bg-indigo-50 dark:text-indigo-400 dark:hover:bg-indigo-500/10";
  return (
    <div className={`border-b border-zinc-100 px-3 py-2.5 dark:border-zinc-800/70 ${markA || markB ? "bg-indigo-50/60 dark:bg-indigo-500/10" : ""}`}>
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <p className="truncate text-sm font-medium">
            {formatStamp(s.startMinute)}
            {markA && <span className="ml-2 rounded bg-indigo-600 px-1.5 py-0.5 text-[10px] font-semibold text-white">A</span>}
            {markB && <span className="ml-1 rounded bg-amber-500 px-1.5 py-0.5 text-[10px] font-semibold text-white">B</span>}
          </p>
          <p className="mt-0.5 text-xs text-zinc-500">
            {formatDuration(s.minutes)} · {num(s.messages)} messages
            {s.messages !== total ? ` · ${num(total)} from selected people` : ""}
          </p>
        </div>
        <div className="flex shrink-0 gap-1">
          <button type="button" className={button} onClick={onA}>
            Set as A
          </button>
          <button type="button" className={button} onClick={onB}>
            Set as B
          </button>
          <button type="button" className={button} onClick={onShow}>
            Show messages
          </button>
        </div>
      </div>
      <div className="mt-2 flex h-2 overflow-hidden rounded-full bg-zinc-100 dark:bg-zinc-800">
        {people.map((id, i) =>
          s.byPerson[i] > 0 ? (
            <div
              key={id}
              className={avatarColor(id)}
              style={{ width: `${(s.byPerson[i] / total) * 100}%` }}
              title={`${nameOf(ctx.thread, id)}: ${num(s.byPerson[i])}`}
            />
          ) : null,
        )}
      </div>
    </div>
  );
}

function SessionPair({ ctx, a, b }: { ctx: TabContext; a: SessionSummary; b: SessionSummary }) {
  const filterA = sessionFilter(ctx.filter, a);
  const filterB = sessionFilter(ctx.filter, b);
  const { sessionGapMin, responseMaxMin, responseExcludeKinds } = ctx.options;
  const ca = useStats<ComparisonStats>(ctx.cache, statsKey("compare", filterA, sessionGapMin, responseMaxMin, responseExcludeKinds), () =>
    ctx.api.statsCompare(filterA, ctx.options),
  );
  const cb = useStats<ComparisonStats>(ctx.cache, statsKey("compare", filterB, sessionGapMin, responseMaxMin, responseExcludeKinds), () =>
    ctx.api.statsCompare(filterB, ctx.options),
  );
  const label = (s: SessionSummary) => formatDayNumber(Math.floor(s.startMinute / 1440));

  if (ca.error || cb.error) return <p className="text-sm text-red-500">{ca.error ?? cb.error}</p>;
  if (!ca.data || !cb.data) return <p className="py-8 text-center text-sm text-zinc-500">Comparing conversations...</p>;
  return (
    <div className={`flex flex-col gap-4 transition-opacity ${ca.loading || cb.loading ? "opacity-60" : ""}`}>
      <ComparisonTable ctx={ctx} a={ca.data} b={cb.data} labelA={label(a)} labelB={label(b)} />
    </div>
  );
}

function sessionFilter(base: StatsFilter, s: SessionSummary): StatsFilter {
  return { ...base, fromMinute: s.startMinute, toMinute: s.endMinute };
}

function ChartLike({ children }: { children: React.ReactNode }) {
  return <section className="rounded-xl border border-zinc-200 p-4 dark:border-zinc-800">{children}</section>;
}
