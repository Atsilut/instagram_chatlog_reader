// SPDX-License-Identifier: AGPL-3.0-or-later

export interface LibraryStats {
  threads: number;
  messages: number;
  media: number;
}

export interface LibraryInfo {
  root: string;
  stats: LibraryStats;
}

export interface ParticipantInfo {
  id: number;
  threadId: number;
  displayName: string;
  alias: string | null;
  isOwner: boolean;
}

export interface ThreadSummary {
  id: number;
  title: string;
  kind: "direct" | "group" | null;
  messageCount: number;
  lastSortKey: number | null;
  lastText: string | null;
  lastKind: string | null;
  lastParticipantId: number | null;
  participants: ParticipantInfo[];
  /** Left out of the main list. Still in the library, and still searchable while open. */
  hidden: boolean;
}

export interface MediaView {
  id: number;
  mime: string | null;
  storePath: string | null;
  width: number | null;
  height: number | null;
  present: boolean;
}

export type PartType = "photo" | "video" | "audio" | "gif" | "file" | "share" | "link" | "remote_gif";

export interface PartView {
  type: PartType;
  url: string | null;
  caption: string | null;
  author: string | null;
  media: MediaView | null;
}

export interface ReactionView {
  emoji: string;
  participantId: number;
}

export type MessageKind = "text" | "media" | "share" | "link" | "reaction_notice" | "like" | "empty";

export interface MessageView {
  id: number;
  sortKey: number;
  /** Wall-clock minutes since 1970 as printed in the export (no timezone). */
  tsMinute: number;
  participantId: number;
  kind: MessageKind;
  text: string | null;
  parts: PartView[];
  reactions: ReactionView[];
  missingFromLatest: boolean;
}

export type MessageWindow =
  | { kind: "latest" }
  | { kind: "before"; sortKey: number }
  | { kind: "after"; sortKey: number }
  | { kind: "around"; sortKey: number };

export interface SearchFilters {
  threadId?: number | null;
  participantId?: number | null;
  fromMinute?: number | null;
  toMinute?: number | null;
}

/** `bestMatch` is only meaningful for deep search. */
export type SearchOrder = "bestMatch" | "oldest" | "newest";

export interface SearchQuery {
  text: string;
  filters: SearchFilters;
  order: SearchOrder;
  offset: number;
  limit: number;
  /** Also match verb forms (loved, have loved) and typos of them. Plurals still match when this is false. */
  similarWords: boolean;
}

export interface HitView {
  threadId: number;
  message: MessageView;
}

export interface SearchResponse {
  total: number;
  hits: HitView[];
}

export interface IndexStatus {
  pending: number;
  indexing: boolean;
}

export interface IndexProgress {
  done: number;
  total: number;
}

export interface DeepProgress {
  scanned: number;
  total: number;
  matches: number;
}

export interface DeepDone {
  matches: number;
  cancelled: boolean;
  error: string | null;
}

/** Which messages of one chat statistics cover. Minutes are wall-clock and inclusive. */
export interface StatsFilter {
  threadId: number;
  fromMinute: number | null;
  toMinute: number | null;
  /** Empty means everyone. */
  participantIds: number[];
}

export interface StatsOptions {
  /** A silence longer than this starts a new conversation session. */
  sessionGapMin: number;
}

export interface StatsBounds {
  firstMinute: number;
  lastMinute: number;
  messages: number;
}

/** Attachments by type. `gif` includes GIPHY links; `share` is a shared post, reel or story. */
export interface MediaCounts {
  photo: number;
  video: number;
  audio: number;
  gif: number;
  file: number;
  share: number;
}

export interface Totals {
  messages: number;
  /** Messages with written text left after URLs are removed. */
  textMessages: number;
  words: number;
  characters: number;
  uniqueWords: number;
  media: MediaCounts;
  mediaTotal: number;
  links: number;
  likes: number;
  avgChars: number;
  avgWords: number;
  perDay: number;
  perActiveDay: number;
  perMonth: number;
}

export interface PersonTotals extends Totals {
  participantId: number;
  /** Part of all counted messages, 0..1. */
  share: number;
}

export interface MonthCount {
  /** `year * 12 + month0`. */
  month: number;
  total: number;
  byPerson: number[];
}

export interface Bucket {
  min: number;
  /** `null` for the open-ended last bucket. */
  max: number | null;
  total: number;
  byPerson: number[];
}

/** Every `byPerson` list follows the order of `people`. */
export interface OverviewStats {
  total: Totals;
  people: PersonTotals[];
  firstMinute: number | null;
  lastMinute: number | null;
  spanDays: number;
  activeDays: number;
  months: MonthCount[];
  lengthHistogram: Bucket[];
  wordsHistogram: Bucket[];
}

export interface DayPoint {
  /** Days since 1970-01-01. */
  day: number;
  total: number;
  byPerson: number[];
  firstMinuteOfDay: number;
  lastMinuteOfDay: number;
  firstSortKey: number;
  lastSortKey: number;
}

export interface Point {
  total: number;
  byPerson: number[];
}

export interface YearCount {
  year: number;
  total: number;
  byPerson: number[];
}

export interface WeekSplit {
  weekdayMessages: number;
  weekendMessages: number;
  weekdayDays: number;
  weekendDays: number;
  avgPerWeekday: number;
  avgPerWeekendDay: number;
}

export interface LateNight {
  /** Messages sent from midnight to 4:59 AM. */
  messages: number;
  share: number;
  byPerson: number[];
  busiestDay: number | null;
  busiestDayMessages: number;
}

export interface SessionInfo {
  startMinute: number;
  endMinute: number;
  minutes: number;
  messages: number;
  firstSortKey: number;
  lastSortKey: number;
}

export interface SessionStats {
  count: number;
  avgMinutes: number;
  avgMessages: number;
  longest: SessionInfo | null;
}

export interface Gap {
  minutes: number;
  fromMinute: number;
  toMinute: number;
  beforeSortKey: number;
  afterSortKey: number;
}

export interface Streak {
  days: number;
  firstDay: number;
  lastDay: number;
}

export interface DayMinute {
  day: number;
  minuteOfDay: number;
  sortKey: number;
}

export interface DayBounds {
  avgFirstMinute: number | null;
  avgLastMinute: number | null;
  earliestFirst: DayMinute | null;
  latestLast: DayMinute | null;
}

/** Every `byPerson` list follows the order of `people` (participant ids). */
export interface ActivityStats {
  people: number[];
  days: DayPoint[];
  /** 24 entries. */
  hourly: Point[];
  /** 7 entries, Sunday first. */
  weekday: Point[];
  months: MonthCount[];
  years: YearCount[];
  /** `[weekday][hour]`, Sunday first. */
  heatmap: number[][];
  peakHours: number[];
  peakDays: DayPoint[];
  weekend: WeekSplit;
  lateNight: LateNight;
  /** Built from everyone's messages, whatever the participant selection. */
  sessions: SessionStats;
  longestGap: Gap | null;
  streak: Streak | null;
  dayBounds: DayBounds;
}

export interface ImportProgress {
  pages_done: number;
  pages_total: number;
  chat: string;
}

export interface TzShift {
  chat: string;
  export: string;
  minutes: number;
  evidence: number;
}

export interface ImportReport {
  exports: number;
  threads: number;
  pages_parsed: number;
  parse_issues: number;
  days_skipped: number;
  days_merged: number;
  messages_new: number;
  messages_existing: number;
  media_files_stored: number;
  media_missing: number;
  tz_shifts: TzShift[];
  warnings: string[];
  scan: { files: number; exports: number; threads: number; pages: number; skipped_request_pages: number };
}

export interface ImportFinished {
  report: ImportReport | null;
  error: string | null;
  cancelled: boolean;
}
