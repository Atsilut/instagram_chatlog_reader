// SPDX-License-Identifier: AGPL-3.0-or-later

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useApi, type DrillQuery, type StatsBounds, type StatsFilter, type ThreadSummary } from "../../api";
import { activeTimeZone, threadTitle } from "../../lib/format";
import { useDisplaySettings } from "../../lib/settings";
import {
  alwaysCountWord,
  getStatsSettings,
  hideWord,
  REPLY_KINDS,
  resetWord,
  RESPONSE_MAX_MAX,
  RESPONSE_MAX_MIN,
  SESSION_GAP_MAX,
  SESSION_GAP_MIN,
  setReplyKindExcluded,
  setStatsSettings,
  useStatsSettings,
  type ReplyKind,
  type StatsSettings,
} from "../../lib/statsSettings";
import { ActivityTab } from "./ActivityTab";
import type { DrillOpts, TabContext } from "./common";
import { CompareTab } from "./CompareTab";
import { DrillPanel, type DrillRequest } from "./DrillPanel";
import { FilterBar } from "./FilterBar";
import { InteractionsTab } from "./InteractionsTab";
import { MessagesTab } from "./MessagesTab";
import { OverviewTab } from "./OverviewTab";
import { periodRange, type Period } from "./period";
import { RecordsTab } from "./RecordsTab";
import type { StatsCache } from "./useStats";
import { WordsTab } from "./WordsTab";

const TABS = [
  { id: "overview", label: "Overview" },
  { id: "messages", label: "Messages" },
  { id: "words", label: "Words & Emojis" },
  { id: "activity", label: "Activity" },
  { id: "interactions", label: "Interactions" },
  { id: "records", label: "Records" },
  { id: "compare", label: "Compare" },
] as const;

type Tab = (typeof TABS)[number]["id"];

interface Props {
  thread: ThreadSummary;
  /** Kept mounted but not shown while the chat is, so everything stays as it was. */
  hidden?: boolean;
  onBack: () => void;
  /** Shows the chat centred on a message; statistics stay as they are behind it. */
  onOpenMessage: (sortKey: number) => void;
}

export function StatsView({ thread, hidden = false, onBack, onOpenMessage }: Props) {
  const api = useApi();
  useDisplaySettings();
  const settings = useStatsSettings();
  const [tab, setTab] = useState<Tab>("overview");
  const [period, setPeriod] = useState<Period>({ kind: "all" });
  const [selected, setSelected] = useState<number[]>(() => thread.participants.map((p) => p.id));
  const [bounds, setBounds] = useState<StatsBounds | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [drill, setDrill] = useState<DrillRequest | null>(null);
  const cache = useRef<StatsCache>(new Map()).current;
  const body = useRef<HTMLDivElement>(null);
  /** Hiding the view loses its scroll position, so it is tracked and put back. */
  const scrollTop = useRef(0);

  useLayoutEffect(() => {
    if (!hidden && body.current) body.current.scrollTop = scrollTop.current;
  }, [hidden]);

  const { fromMinute, toMinute } = periodRange(period);
  const timeZone = activeTimeZone();
  const everyone = selected.length === thread.participants.length;
  const filter = useMemo(
    () => ({ threadId: thread.id, fromMinute, toMinute, participantIds: everyone ? [] : selected, timeZone }),
    [thread.id, fromMinute, toMinute, everyone, selected, timeZone],
  );
  const options = useMemo(
    () => ({
      sessionGapMin: settings.sessionGapMin,
      extraStopWords: settings.extraStopWords,
      removedStopWords: settings.removedStopWords,
      responseMaxMin: settings.responseMaxMin,
      responseExcludeKinds: settings.responseExcludeKinds,
    }),
    [settings.sessionGapMin, settings.extraStopWords, settings.removedStopWords, settings.responseMaxMin, settings.responseExcludeKinds],
  );

  useEffect(() => {
    setDrill(null);
  }, [filter]);

  const openDrill = useCallback((query: DrillQuery, title: string, opts?: DrillOpts) => {
    let next: StatsFilter | undefined = opts?.filter;
    if (opts?.participantId !== undefined) {
      next = { ...(next ?? filter), participantIds: [opts.participantId] };
    }
    setDrill({
      query,
      title,
      filter: next,
      terms: opts?.terms,
    });
  }, [filter]);

  const ctx: TabContext = {
    api,
    cache,
    thread,
    filter,
    options,
    perThousand: settings.perThousand,
    onOpenMessage,
    drill: openDrill,
  };

  useEffect(() => {
    let alive = true;
    api.statsBounds(thread.id).then(
      (b) => alive && setBounds(b),
      (e) => alive && setError(String(e)),
    );
    return () => {
      alive = false;
    };
  }, [api, thread.id]);

  return (
    <section className={`${hidden ? "hidden" : "flex"} min-w-0 flex-1 flex-col`}>
      <header className="flex items-center gap-3 border-b border-zinc-200 px-5 py-3 dark:border-zinc-800">
        <button className="rounded-lg px-2 py-1.5 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800" onClick={onBack} title="Back to the chat">
          ‹ Chat
        </button>
        <div className="min-w-0 flex-1">
          <h1 className="truncate text-[15px] font-semibold">Statistics · {threadTitle(thread)}</h1>
          <p className="text-xs text-zinc-500">{bounds ? `${bounds.messages.toLocaleString()} messages` : "Everything is computed on this computer."}</p>
        </div>
        <SettingsPopover settings={settings} />
      </header>

      <FilterBar
        thread={thread}
        bounds={bounds}
        period={period}
        onPeriod={setPeriod}
        selected={selected}
        onSelected={setSelected}
        perThousand={settings.perThousand}
        onPerThousand={(perThousand) => setStatsSettings({ perThousand })}
      />

      <nav className="flex gap-1 border-b border-zinc-200 px-4 dark:border-zinc-800">
        {TABS.map((t) => (
          <button
            key={t.id}
            className={`-mb-px border-b-2 px-3 py-2 text-sm ${
              tab === t.id ? "border-indigo-600 font-medium text-indigo-600 dark:border-indigo-400 dark:text-indigo-400" : "border-transparent text-zinc-500 hover:text-zinc-800 dark:hover:text-zinc-200"
            }`}
            onClick={() => setTab(t.id)}
          >
            {t.label}
          </button>
        ))}
      </nav>

      <div className="flex min-h-0 flex-1">
        <div
          ref={body}
          className="min-w-0 flex-1 overflow-y-auto p-5"
          onScroll={(e) => {
            if (!hidden) scrollTop.current = e.currentTarget.scrollTop;
          }}
        >
          {error ? (
            <p className="text-sm text-red-500">{error}</p>
          ) : tab === "overview" ? (
            <OverviewTab ctx={ctx} />
          ) : tab === "messages" ? (
            <MessagesTab ctx={ctx} />
          ) : tab === "words" ? (
            <WordsTab ctx={ctx} />
          ) : tab === "activity" ? (
            <ActivityTab ctx={ctx} />
          ) : tab === "interactions" ? (
            <InteractionsTab ctx={ctx} />
          ) : tab === "records" ? (
            <RecordsTab ctx={ctx} />
          ) : (
            <CompareTab ctx={ctx} bounds={bounds} periodA={period} />
          )}
        </div>
        {drill && (
          <DrillPanel
            thread={thread}
            filter={filter}
            options={options}
            request={drill}
            onClose={() => setDrill(null)}
            onOpenMessage={onOpenMessage}
          />
        )}
      </div>
    </section>
  );
}

const REPLY_KIND_LABELS: Record<ReplyKind, string> = {
  like: "Likes",
  media: "Photos and videos",
  share: "Shared posts",
  link: "Links",
};

/** A number of minutes saved on blur or Enter; `read` gives the value as stored. */
function MinutesField({ label, value, min, max, onCommit, read }: { label: string; value: number; min: number; max: number; onCommit: (minutes: number) => void; read: () => number }) {
  const [draft, setDraft] = useState(String(value));
  useEffect(() => setDraft(String(value)), [value]);
  const commit = () => {
    onCommit(Number(draft));
    setDraft(String(read()));
  };
  return (
    <label className="flex items-center justify-between gap-2 font-medium">
      {label}
      <input
        type="number"
        min={min}
        max={max}
        className="w-20 rounded-md bg-zinc-100 px-2 py-1 text-right outline-none focus:ring-2 focus:ring-indigo-500 dark:bg-zinc-800"
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => e.key === "Enter" && commit()}
      />
    </label>
  );
}

function SettingsPopover({ settings }: { settings: StatsSettings }) {
  const [open, setOpen] = useState(false);
  const [word, setWord] = useState("");
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onPointer = (e: MouseEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onPointer);
    return () => document.removeEventListener("mousedown", onPointer);
  }, [open]);

  const addWord = (add: (w: string) => void) => {
    if (!word.trim()) return;
    add(word);
    setWord("");
  };
  const button = "rounded-md px-2 py-1 font-medium text-indigo-600 hover:bg-indigo-50 disabled:opacity-40 dark:text-indigo-400 dark:hover:bg-indigo-500/10";

  return (
    <div className="relative" ref={root}>
      <button
        className="rounded-lg px-3 py-1.5 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
        onClick={() => setOpen((o) => !o)}
        title="Statistics settings"
      >
        Settings
      </button>
      {open && (
        <div className="absolute top-full right-0 z-30 mt-1 w-80 rounded-xl border border-zinc-200 bg-white p-3 text-xs shadow-lg dark:border-zinc-700 dark:bg-zinc-900">
          <MinutesField
            label="Session gap (minutes)"
            value={settings.sessionGapMin}
            min={SESSION_GAP_MIN}
            max={SESSION_GAP_MAX}
            onCommit={(sessionGapMin) => setStatsSettings({ sessionGapMin })}
            read={() => getStatsSettings().sessionGapMin}
          />
          <p className="mt-2 leading-relaxed text-zinc-500">A silence longer than this starts a new conversation session. Used for sessions, their length, the longest gap and who starts conversations.</p>

          <div className="mt-3 border-t border-zinc-200 pt-3 dark:border-zinc-700">
            <MinutesField
              label="Longest reply counted (minutes)"
              value={settings.responseMaxMin}
              min={RESPONSE_MAX_MIN}
              max={RESPONSE_MAX_MAX}
              onCommit={(responseMaxMin) => setStatsSettings({ responseMaxMin })}
              read={() => getStatsSettings().responseMaxMin}
            />
            <p className="mt-2 leading-relaxed text-zinc-500">A message answers the one before it when it comes within this time, even after a session gap. Later messages are not counted as replies.</p>
            <p className="mt-2 font-medium">Leave out of replies</p>
            <div className="mt-1 grid grid-cols-2 gap-1">
              {REPLY_KINDS.map((kind) => (
                <label key={kind} className="flex items-center gap-1.5">
                  <input type="checkbox" className="accent-indigo-600" checked={settings.responseExcludeKinds.includes(kind)} onChange={(e) => setReplyKindExcluded(kind, e.target.checked)} />
                  {REPLY_KIND_LABELS[kind]}
                </label>
              ))}
            </div>
          </div>

          <div className="mt-3 border-t border-zinc-200 pt-3 dark:border-zinc-700">
            <p className="font-medium">Stop words</p>
            <p className="mt-1 leading-relaxed text-zinc-500">
              Common English and Korean words (the, and, 그냥, 근데) are left out of word rankings, the word cloud and distinctive words. Hide more words, or count a built-in one after all.
            </p>
            <div className="mt-2 flex items-center gap-1">
              <input
                className="min-w-0 flex-1 rounded-md bg-zinc-100 px-2 py-1 outline-none focus:ring-2 focus:ring-indigo-500 dark:bg-zinc-800"
                placeholder="A word"
                value={word}
                onChange={(e) => setWord(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && addWord(hideWord)}
              />
              <button className={button} disabled={!word.trim()} onClick={() => addWord(hideWord)}>
                Hide
              </button>
              <button className={button} disabled={!word.trim()} onClick={() => addWord(alwaysCountWord)}>
                Always count
              </button>
            </div>
            <WordChips label="Hidden" words={settings.extraStopWords} />
            <WordChips label="Always counted" words={settings.removedStopWords} />
          </div>
        </div>
      )}
    </div>
  );
}

function WordChips({ label, words }: { label: string; words: string[] }) {
  if (!words.length) return null;
  return (
    <div className="mt-2">
      <p className="text-zinc-500">{label}</p>
      <div className="mt-1 flex flex-wrap gap-1">
        {words.map((w) => (
          <span key={w} className="flex items-center gap-1 rounded-full bg-zinc-100 py-0.5 pr-1 pl-2 dark:bg-zinc-800">
            {w}
            <button className="rounded-full px-1 text-zinc-500 hover:bg-zinc-200 hover:text-zinc-800 dark:hover:bg-zinc-700 dark:hover:text-zinc-200" title={`Undo for “${w}”`} onClick={() => resetWord(w)}>
              ×
            </button>
          </span>
        ))}
      </div>
    </div>
  );
}
