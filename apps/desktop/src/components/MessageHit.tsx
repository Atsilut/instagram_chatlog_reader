// SPDX-License-Identifier: AGPL-3.0-or-later

import type { HitView, ThreadSummary } from "../api";
import { formatStamp, personName, threadTitle } from "../lib/format";

/** One message in a result list: sender, time and the text around the first match. */
export function MessageHit({
  hit,
  thread,
  showChat,
  terms,
  active,
  onClick,
}: {
  hit: HitView;
  thread: ThreadSummary | undefined;
  showChat: boolean;
  terms: string[];
  active: boolean;
  onClick: () => void;
}) {
  const m = hit.message;
  const sender = thread?.participants.find((p) => p.id === m.participantId);
  const body = m.text || m.parts.map((p) => [p.author, p.caption].filter(Boolean).join(": ")).filter(Boolean).join(" ") || "(attachment)";
  return (
    <button className={`block w-full rounded-xl px-3 py-2.5 text-left ${active ? "bg-indigo-50 dark:bg-indigo-500/15" : "hover:bg-zinc-100 dark:hover:bg-zinc-900"}`} onClick={onClick}>
      <div className="mb-0.5 flex items-baseline justify-between gap-2 text-xs text-zinc-500">
        <span className="truncate">
          {showChat && thread && <span className="font-semibold text-zinc-700 dark:text-zinc-300">{threadTitle(thread)} · </span>}
          {personName(sender)}
          {sender?.isOwner ? " (you)" : ""}
        </span>
        <span className="shrink-0">{formatStamp(m.tsMinute)}</span>
      </div>
      <p className="line-clamp-3 text-sm break-words">
        <Highlighted text={snippet(body, terms)} terms={terms} />
      </p>
    </button>
  );
}

/** Text around the first matching term, so long messages show the relevant part. */
function snippet(text: string, terms: string[]): string {
  const flat = text.replace(/\s+/g, " ");
  if (flat.length <= 160) return flat;
  const lower = flat.toLowerCase();
  const at = terms.map((t) => lower.indexOf(t)).filter((i) => i >= 0).sort((a, b) => a - b)[0] ?? 0;
  const start = Math.max(0, at - 50);
  return `${start > 0 ? "..." : ""}${flat.slice(start, start + 160)}${start + 160 < flat.length ? "..." : ""}`;
}

function Highlighted({ text, terms }: { text: string; terms: string[] }) {
  const usable = terms.filter((t) => t.length >= 2).map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  if (usable.length === 0) return <>{text}</>;
  const parts = text.split(new RegExp(`(${usable.join("|")})`, "gi"));
  return (
    <>
      {parts.map((p, i) =>
        i % 2 === 1 ? (
          <mark key={i} className="rounded bg-yellow-200 px-0.5 text-inherit dark:bg-yellow-500/40">
            {p}
          </mark>
        ) : (
          p
        ),
      )}
    </>
  );
}
