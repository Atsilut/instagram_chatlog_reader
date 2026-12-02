// SPDX-License-Identifier: AGPL-3.0-or-later

import type { ReactNode } from "react";
import type { ApiClient, DrillQuery, ParticipantInfo, StatsFilter, StatsOptions, ThreadSummary } from "../../api";
import { personName } from "../../lib/format";
import type { StatsCache } from "./useStats";

/** Options for listing the messages behind a statistic. */
export interface DrillOpts {
  /** Limits the list to one person; the main period still applies. */
  participantId?: number;
  /** Overrides the main filter, for example a month on a word timeline. */
  filter?: StatsFilter;
  /** Words highlighted in the message previews. */
  terms?: string[];
}

/** What every statistics tab gets from the view. */
export interface TabContext {
  api: ApiClient;
  cache: StatsCache;
  thread: ThreadSummary;
  filter: StatsFilter;
  options: StatsOptions;
  perThousand: boolean;
  onOpenMessage: (sortKey: number) => void;
  /** Opens the side panel with the messages behind a statistic. */
  drill: (query: DrillQuery, title: string, opts?: DrillOpts) => void;
}

export function num(value: number, digits = 1): string {
  return value.toLocaleString(undefined, { maximumFractionDigits: digits });
}

export function percent(share: number): string {
  return `${num(share * 100)}%`;
}

/** `count` per 1,000 of `messages`, or the raw count. */
export function scaled(count: number, messages: number, perThousand: boolean): number {
  if (!perThousand) return count;
  return messages ? (count / messages) * 1000 : 0;
}

export function nameOf(thread: ThreadSummary, participantId: number): string {
  const p: ParticipantInfo | undefined = thread.participants.find((x) => x.id === participantId);
  return p?.isOwner ? `${personName(p)} (you)` : personName(p);
}

/** Shows loading, error and empty states around a tab's content. */
export function TabBody<T>({
  result,
  isEmpty,
  children,
}: {
  result: { data: T | null; loading: boolean; error: string | null };
  isEmpty: (data: T) => boolean;
  children: (data: T) => ReactNode;
}) {
  if (result.error) return <p className="text-sm text-red-500">{result.error}</p>;
  if (!result.data) return <p className="py-16 text-center text-sm text-zinc-500">Counting messages...</p>;
  return (
    <div className={`flex flex-col gap-4 transition-opacity ${result.loading ? "opacity-60" : ""}`}>
      {isEmpty(result.data) ? <p className="py-16 text-center text-sm text-zinc-500">No messages in this period.</p> : children(result.data)}
    </div>
  );
}
