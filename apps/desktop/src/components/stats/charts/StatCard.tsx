// SPDX-License-Identifier: AGPL-3.0-or-later

import type { ReactNode } from "react";

interface Props {
  label: string;
  value: ReactNode;
  hint?: ReactNode;
  /** Makes the card a button, for example to open the message behind a record. */
  onClick?: () => void;
}

export function StatCard({ label, value, hint, onClick }: Props) {
  const body = (
    <>
      <span className="text-xs text-zinc-500">{label}</span>
      <span className="mt-1 truncate text-xl font-semibold tabular-nums">{value}</span>
      {hint && <span className="mt-0.5 truncate text-xs text-zinc-500">{hint}</span>}
    </>
  );
  const frame = "flex min-w-0 flex-col rounded-xl border border-zinc-200 px-4 py-3 text-left dark:border-zinc-800";
  if (!onClick) return <div className={frame}>{body}</div>;
  return (
    <button type="button" className={`${frame} hover:border-indigo-400 hover:bg-indigo-50/50 dark:hover:border-indigo-500 dark:hover:bg-indigo-500/10`} onClick={onClick}>
      {body}
    </button>
  );
}

/** A titled block that holds one chart or table. */
export function ChartCard({ title, note, children }: { title: string; note?: ReactNode; children: ReactNode }) {
  return (
    <section className="rounded-xl border border-zinc-200 p-4 dark:border-zinc-800">
      <header className="mb-3 flex items-baseline justify-between gap-3">
        <h3 className="text-sm font-semibold">{title}</h3>
        {note && <span className="text-xs text-zinc-500">{note}</span>}
      </header>
      {children}
    </section>
  );
}
