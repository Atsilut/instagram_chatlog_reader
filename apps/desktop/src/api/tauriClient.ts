// SPDX-License-Identifier: AGPL-3.0-or-later

import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath, openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import type { ApiClient, Unlisten } from "./client";
import type {
  ActivityStats,
  ComparisonStats,
  DeepDone,
  DeepProgress,
  DrillQuery,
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

export class TauriClient implements ApiClient {
  private root = "";

  async libraryInfo(): Promise<LibraryInfo> {
    const info = await invoke<LibraryInfo>("library_info");
    this.root = info.root;
    return info;
  }

  listThreads(): Promise<ThreadSummary[]> {
    return invoke("list_threads");
  }

  loadMessages(threadId: number, window: MessageWindow, limit: number): Promise<MessageView[]> {
    return invoke("load_messages", { threadId, window, limit });
  }

  setAlias(participantId: number, alias: string | null): Promise<ParticipantInfo[]> {
    return invoke("set_alias", { participantId, alias });
  }

  setHidden(threadId: number, hidden: boolean): Promise<void> {
    return invoke("set_hidden", { threadId, hidden });
  }

  deleteThread(threadId: number): Promise<void> {
    return invoke("delete_thread", { threadId });
  }

  async pickImportSources(kind: "zip" | "folder"): Promise<string[]> {
    const picked =
      kind === "zip"
        ? await open({ multiple: true, filters: [{ name: "Instagram export", extensions: ["zip"] }] })
        : await open({ directory: true, multiple: true });
    if (!picked) return [];
    return Array.isArray(picked) ? picked : [picked];
  }

  startImport(paths: string[]): Promise<void> {
    return invoke("start_import", { paths });
  }

  cancelImport(): Promise<void> {
    return invoke("cancel_import");
  }

  onImportProgress(cb: (p: ImportProgress) => void): Promise<Unlisten> {
    return listen<ImportProgress>("import://progress", (e) => cb(e.payload));
  }

  onImportFinished(cb: (f: ImportFinished) => void): Promise<Unlisten> {
    return listen<ImportFinished>("import://finished", (e) => cb(e.payload));
  }

  onDropPaths(cb: (paths: string[]) => void): Promise<Unlisten> {
    return getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === "drop" && e.payload.paths.length > 0) cb(e.payload.paths);
    });
  }

  search(query: SearchQuery): Promise<SearchResponse> {
    return invoke("search", { query });
  }

  indexStatus(): Promise<IndexStatus> {
    return invoke("index_status");
  }

  onIndexProgress(cb: (p: IndexProgress) => void): Promise<Unlisten> {
    return listen<IndexProgress>("index://progress", (e) => cb(e.payload));
  }

  onIndexDone(cb: (error: string | null) => void): Promise<Unlisten> {
    return listen<string | null>("index://done", (e) => cb(e.payload));
  }

  startDeepSearch(text: string, filters: SearchFilters): Promise<void> {
    return invoke("start_deep_search", { text, filters });
  }

  cancelDeepSearch(): Promise<void> {
    return invoke("cancel_deep_search");
  }

  onDeepProgress(cb: (p: DeepProgress) => void): Promise<Unlisten> {
    return listen<DeepProgress>("deep://progress", (e) => cb(e.payload));
  }

  onDeepDone(cb: (d: DeepDone) => void): Promise<Unlisten> {
    return listen<DeepDone>("deep://done", (e) => cb(e.payload));
  }

  deepPage(order: SearchOrder, offset: number, limit: number): Promise<SearchResponse> {
    return invoke("deep_page", { order, offset, limit });
  }

  statsBounds(threadId: number): Promise<StatsBounds | null> {
    return invoke("stats_bounds", { threadId });
  }

  statsOverview(filter: StatsFilter): Promise<OverviewStats> {
    return invoke("stats_overview", { filter });
  }

  statsActivity(filter: StatsFilter, options: StatsOptions): Promise<ActivityStats> {
    return invoke("stats_activity", { filter, options });
  }

  statsWords(filter: StatsFilter, options: StatsOptions): Promise<WordStats> {
    return invoke("stats_words", { filter, options });
  }

  statsEmoji(filter: StatsFilter): Promise<EmojiStats> {
    return invoke("stats_emoji", { filter });
  }

  statsWordTimeline(filter: StatsFilter, query: string): Promise<WordTimeline> {
    return invoke("stats_word_timeline", { filter, query });
  }

  statsInteractions(filter: StatsFilter, options: StatsOptions): Promise<InteractionStats> {
    return invoke("stats_interactions", { filter, options });
  }

  statsCompare(filter: StatsFilter, options: StatsOptions): Promise<ComparisonStats> {
    return invoke("stats_compare", { filter, options });
  }

  statsRecords(filter: StatsFilter, options: StatsOptions): Promise<RecordStats> {
    return invoke("stats_records", { filter, options });
  }

  statsDrill(filter: StatsFilter, query: DrillQuery, options: StatsOptions, offset: number, limit: number): Promise<SearchResponse> {
    return invoke("stats_drill", { filter, query, options, offset, limit });
  }

  statsSessions(filter: StatsFilter, options: StatsOptions): Promise<SessionList> {
    return invoke("stats_sessions", { filter, options });
  }

  mediaUrl(storePath: string): string {
    return convertFileSrc(this.absolute(storePath));
  }

  openMedia(storePath: string): Promise<void> {
    return openPath(this.absolute(storePath));
  }

  revealMedia(storePath: string): Promise<void> {
    return revealItemInDir(this.absolute(storePath));
  }

  openUrl(url: string): Promise<void> {
    return openUrl(url);
  }

  private absolute(storePath: string): string {
    const sep = this.root.includes("\\") ? "\\" : "/";
    return `${this.root}${sep}${storePath.split("/").join(sep)}`;
  }
}
