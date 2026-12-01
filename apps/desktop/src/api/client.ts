// SPDX-License-Identifier: AGPL-3.0-or-later

import type {
  ActivityStats,
  ComparisonStats,
  DeepDone,
  DrillQuery,
  DeepProgress,
  EmojiStats,
  ImportFinished,
  ImportProgress,
  IndexProgress,
  IndexStatus,
  InteractionStats,
  LibraryInfo,
  MessageView,
  MessageWindow,
  OverviewStats,
  ParticipantInfo,
  RecordStats,
  SearchFilters,
  SearchOrder,
  SearchQuery,
  SearchResponse,
  SessionList,
  StatsBounds,
  StatsFilter,
  StatsOptions,
  ThreadSummary,
  WordStats,
  WordTimeline,
} from "./types";

export type Unlisten = () => void;

/**
 * Everything the UI needs from the backend. The desktop app implements it over
 * Tauri IPC; the planned Docker/browser mode will implement it over HTTP.
 */
export interface ApiClient {
  libraryInfo(): Promise<LibraryInfo>;
  listThreads(): Promise<ThreadSummary[]>;
  loadMessages(threadId: number, window: MessageWindow, limit: number): Promise<MessageView[]>;
  /** Returns the thread's participants after the change. */
  setAlias(participantId: number, alias: string | null): Promise<ParticipantInfo[]>;
  /** Hides a chat from the main list, or shows it again. The messages stay. */
  setHidden(threadId: number, hidden: boolean): Promise<void>;
  /** Removes the chat from this library. A later import that contains it brings it back. */
  deleteThread(threadId: number): Promise<void>;

  /** Lets the user choose ZIP files or one folder; resolves to [] when cancelled. */
  pickImportSources(kind: "zip" | "folder"): Promise<string[]>;
  startImport(paths: string[]): Promise<void>;
  cancelImport(): Promise<void>;
  onImportProgress(cb: (p: ImportProgress) => void): Promise<Unlisten>;
  onImportFinished(cb: (f: ImportFinished) => void): Promise<Unlisten>;
  /** Files or folders dropped onto the window. */
  onDropPaths(cb: (paths: string[]) => void): Promise<Unlisten>;

  search(query: SearchQuery): Promise<SearchResponse>;
  indexStatus(): Promise<IndexStatus>;
  onIndexProgress(cb: (p: IndexProgress) => void): Promise<Unlisten>;
  /** `error` is set when indexing failed. */
  onIndexDone(cb: (error: string | null) => void): Promise<Unlisten>;
  /** Scans every message in the background; read matches with `deepPage`. */
  startDeepSearch(text: string, filters: SearchFilters): Promise<void>;
  cancelDeepSearch(): Promise<void>;
  onDeepProgress(cb: (p: DeepProgress) => void): Promise<Unlisten>;
  onDeepDone(cb: (d: DeepDone) => void): Promise<Unlisten>;
  /** A page of the latest deep search's matches so far. */
  deepPage(order: SearchOrder, offset: number, limit: number): Promise<SearchResponse>;

  /** First and last message time of a chat; `null` when it has no messages. */
  statsBounds(threadId: number): Promise<StatsBounds | null>;
  statsOverview(filter: StatsFilter): Promise<OverviewStats>;
  statsActivity(filter: StatsFilter, options: StatsOptions): Promise<ActivityStats>;
  statsWords(filter: StatsFilter, options: StatsOptions): Promise<WordStats>;
  statsEmoji(filter: StatsFilter): Promise<EmojiStats>;
  /** Monthly uses of a word, or of a phrase of up to six words. */
  statsWordTimeline(filter: StatsFilter, query: string): Promise<WordTimeline>;
  statsInteractions(filter: StatsFilter, options: StatsOptions): Promise<InteractionStats>;
  statsCompare(filter: StatsFilter, options: StatsOptions): Promise<ComparisonStats>;
  statsRecords(filter: StatsFilter, options: StatsOptions): Promise<RecordStats>;
  /** A page of the messages behind a statistic, oldest first. */
  statsDrill(filter: StatsFilter, query: DrillQuery, options: StatsOptions, offset: number, limit: number): Promise<SearchResponse>;
  /** Every conversation session of the period. */
  statsSessions(filter: StatsFilter, options: StatsOptions): Promise<SessionList>;

  /** URL for a stored media file (`storePath` is relative to the library root). */
  mediaUrl(storePath: string): string;
  openMedia(storePath: string): Promise<void>;
  /** Shows a stored file in the system file manager instead of opening it. */
  revealMedia(storePath: string): Promise<void>;
  openUrl(url: string): Promise<void>;
}
