// SPDX-License-Identifier: AGPL-3.0-or-later

import { useEffect, useRef, useState } from "react";
import type { DrillQuery, HitView, StatsFilter, StatsOptions, ThreadSummary } from "../../api";
import { useApi } from "../../api";
import { MessageHit } from "../MessageHit";

const PAGE = 50;

export interface DrillRequest {
  query: DrillQuery;
  title: string;
  /** Overrides the main filter, for example a month inside a word timeline. */
  filter?: StatsFilter;
  terms?: string[];
}

interface Props {
  thread: ThreadSummary;
  filter: StatsFilter;
  options: StatsOptions;
  request: DrillRequest;
  onClose: () => void;
  onOpenMessage: (sortKey: number) => void;
}

/** Side panel listing the messages behind a statistic, like the search results. */
export function DrillPanel({ thread, filter, options, request, onClose, onOpenMessage }: Props) {
  const api = useApi();
  const [hits, setHits] = useState<HitView[]>([]);
  const [total, setTotal] = useState<number | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const requestId = useRef(0);
  const terms = request.terms ?? [];
  const usedFilter = request.filter ?? filter;

  useEffect(() => {
    const id = ++requestId.current;
    setHits([]);
    setTotal(null);
    setSelected(null);
    setLoading(true);
    setError(null);
    api.statsDrill(usedFilter, request.query, options, 0, PAGE).then(
      (r) => {
        if (id !== requestId.current) return;
        setTotal(r.total);
        setHits(r.hits);
        setLoading(false);
      },
      (e) => {
        if (id !== requestId.current) return;
        setError(String(e));
        setLoading(false);
      },
    );
  }, [api, usedFilter, options, request.query]);

  const loadMore = async () => {
    const id = ++requestId.current;
    setLoading(true);
    try {
      const r = await api.statsDrill(usedFilter, request.query, options, hits.length, PAGE);
      if (id !== requestId.current) return;
      setTotal(r.total);
      setHits((h) => [...h, ...r.hits]);
    } catch (e) {
      if (id === requestId.current) setError(String(e));
    } finally {
      if (id === requestId.current) setLoading(false);
    }
  };

  const open = (h: HitView) => {
    setSelected(h.message.id);
    onOpenMessage(h.message.sortKey);
  };

  return (
    <aside className="flex w-[380px] shrink-0 flex-col border-l border-zinc-200 dark:border-zinc-800">
      <div className="flex items-center gap-2 px-4 pt-4 pb-2">
        <h2 className="min-w-0 flex-1 truncate text-base font-semibold" title={request.title}>
          {request.title}
        </h2>
        <button className="rounded-full p-1 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800" onClick={onClose} aria-label="Close">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
            <path d="M6 6l12 12M18 6L6 18" />
          </svg>
        </button>
      </div>

      <div className="flex-1 overflow-y-auto px-2 pb-4">
        {error && <p className="px-2 text-sm text-red-500">{error}</p>}
        {total !== null && (
          <p className="px-2 pb-2 text-xs text-zinc-500">
            {loading && hits.length === 0 ? "Loading..." : `${total.toLocaleString()} message${total === 1 ? "" : "s"}`}
          </p>
        )}
        {hits.map((h) => (
          <MessageHit
            key={h.message.id}
            hit={h}
            thread={thread}
            showChat={false}
            terms={terms}
            active={selected === h.message.id}
            onClick={() => open(h)}
          />
        ))}
        {total !== null && hits.length < total && (
          <button
            className="mx-2 my-2 w-[calc(100%-1rem)] rounded-lg bg-zinc-100 py-2 text-sm hover:bg-zinc-200 dark:bg-zinc-900 dark:hover:bg-zinc-800"
            onClick={() => void loadMore()}
            disabled={loading}
          >
            Load more
          </button>
        )}
        {!loading && total === 0 && <p className="px-2 py-8 text-center text-sm text-zinc-500">No messages.</p>}
      </div>
    </aside>
  );
}
