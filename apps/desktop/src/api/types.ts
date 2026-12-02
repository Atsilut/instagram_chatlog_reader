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

/** Which messages of one chat statistics cover. Minutes are UTC instants and inclusive. */
export interface StatsFilter {
  threadId: number;
  fromMinute: number | null;
  toMinute: number | null;
  /** Empty means everyone. */
  participantIds: number[];
  /** IANA zone for hours, weekdays, and days. */
  timeZone: string;
}

export interface StatsOptions {
  /** A silence longer than this starts a new conversation session. */
  sessionGapMin: number;
  /** Words left out of word rankings on top of the built-in stop words. Missing means none. */
  extraStopWords?: string[];
  /** Built-in stop words that should be counted after all. Missing means none. */
  removedStopWords?: string[];
  /** A reply later than this many minutes is not a response. Missing means 360. */
  responseMaxMin?: number;
  /** Message kinds (`like`, `media`, `share`, `link`) left out of reply pairing. */
  responseExcludeKinds?: string[];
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

/** A word or phrase counted for everyone and for each person. */
export interface WordCount {
  word: string;
  total: number;
  byPerson: number[];
}

export interface Term {
  word: string;
  count: number;
}

export interface Distinctive {
  word: string;
  count: number;
  /** z-score of the log-odds ratio against everyone else; higher is more typical. */
  score: number;
}

/** Messages by how they use capital letters; messages without cased letters are left out. */
export interface Capitalization {
  lowercase: number;
  capitalized: number;
  allCaps: number;
  mixed: number;
}

export interface PersonWords {
  participantId: number;
  messages: number;
  words: number;
  uniqueWords: number;
  /** Mean share of different words per sample of `sampleSize` words, 0..1; `null` below one sample. */
  diversity: number | null;
  topWords: Term[];
  distinctive: Distinctive[];
  /** Part of this person's different words (stop words aside) that everyone used. */
  sharedShare: number;
  capitalization: Capitalization;
}

export type WordCategory = "laughter" | "agreement" | "surprise" | "affection" | "intensifiers" | "abbreviations" | "slang";

export interface CategoryCount {
  category: WordCategory;
  total: number;
  byPerson: number[];
  topTerms: WordCount[];
}

export interface WordRecord {
  word: string;
  /** In grapheme clusters. */
  length: number;
  uses: number;
  participantId: number;
  sortKey: number;
}

export interface RepeatRecord {
  word: string;
  count: number;
  participantId: number;
  sortKey: number;
}

/** Every `byPerson` list follows the order of `people`. */
export interface WordStats {
  totalWords: number;
  uniqueWords: number;
  /** Words per diversity sample, the same for everyone; `null` when nobody wrote enough. */
  sampleSize: number | null;
  people: PersonWords[];
  /** Stop words left out. */
  topWords: WordCount[];
  bigrams: WordCount[];
  trigrams: WordCount[];
  /** Repeated phrases of 3 to 6 words, without shorter ones that only occur inside them. */
  phrases: WordCount[];
  /** Words everyone used, by the smallest count of any person. */
  shared: WordCount[];
  sharedWords: number;
  categories: CategoryCount[];
  longestWords: WordRecord[];
  mostRepeated: RepeatRecord[];
}

export interface WordTimeline {
  /** The query as counted: lowercased, squeezed and without Korean particles. */
  query: string[];
  total: number;
  byPerson: number[];
  months: MonthCount[];
}

/** An emoji, emoticon or punctuation mark counted for everyone and for each person. */
export interface LabelCount {
  label: string;
  total: number;
  byPerson: number[];
}

export interface DistinctiveEmoji {
  emoji: string;
  count: number;
  score: number;
}

export interface PersonEmoji {
  participantId: number;
  messages: number;
  emoji: number;
  uniqueEmoji: number;
  /** Different emoji per emoji used, 0..1. */
  diversity: number;
  messagesWithEmoji: number;
  /** Part of this person's messages with at least one emoji, 0..1. */
  emojiShare: number;
  distinctive: DistinctiveEmoji[];
}

/** A word written with a letter held down, under its counted form. */
export interface StretchedWord {
  word: string;
  /** The longest spelling seen, lowercased. */
  longest: string;
  total: number;
  byPerson: number[];
}

export interface Expressions {
  emoticons: LabelCount[];
  /** `!`, `!!`, `?`, `??`, `?!` and `...`; a run of marks counts once. */
  punctuation: LabelCount[];
  stretched: StretchedWord[];
  stretchedByPerson: number[];
  /** Messages with at least three cased letters, all capitals. */
  allCapsByPerson: number[];
  /** Laughs by kind and the 😂 and 🤣 emoji, most used first. */
  laughter: LabelCount[];
}

/** Every `byPerson` list follows the order of `people`. */
export interface EmojiStats {
  messages: number;
  emoji: number;
  uniqueEmoji: number;
  diversity: number;
  messagesWithEmoji: number;
  emojiShare: number;
  people: PersonEmoji[];
  topEmoji: LabelCount[];
  /** Runs of two or more emoji written together. */
  sequences: LabelCount[];
  months: MonthCount[];
  expressions: Expressions;
}

/** A message from someone other than the sender of the message before it, within the response window. */
export interface Response {
  /** Who replied. */
  participantId: number;
  /** Who sent the message being answered. */
  toParticipantId: number;
  minutes: number;
  /** When the reply was sent. */
  minute: number;
  sortKey: number;
  /** The message being answered. */
  promptSortKey: number;
}

export interface ResponseSummary {
  count: number;
  avgMinutes: number;
  medianMinutes: number | null;
  /** The earliest of the fastest responses. */
  fastest: Response | null;
  /** The earliest of the slowest responses. */
  slowest: Response | null;
}

/** Responses that took `min..=max` minutes. */
export interface ResponseBucket {
  min: number;
  max: number;
  total: number;
  byPerson: number[];
}

export interface HourResponses {
  count: number;
  avgMinutes: number;
  medianMinutes: number | null;
}

/** Consecutive messages from one person with nobody else writing in between. */
export interface Run {
  participantId: number;
  messages: number;
  minutes: number;
  startMinute: number;
  firstSortKey: number;
  lastSortKey: number;
}

export interface PersonInteractions {
  participantId: number;
  messages: number;
  /** Messages from everyone else, selected or not. */
  received: number;
  sentReceivedRatio: number;
  responses: ResponseSummary;
  initiated: number;
  ended: number;
  /** Part of all sessions this person started, 0..1. */
  initiationShare: number;
  runs: number;
  avgRun: number;
  /** Runs of two or more messages. */
  doubleTexts: number;
  doubleTextShare: number;
  /** Messages sent directly after one's own message. */
  consecutive: number;
  longestRun: Run | null;
  questions: number;
  questionShare: number;
  /** Text responses of one to three words. */
  shortReplies: number;
  /** Responses with more words than `longReplyWords`. */
  longReplies: number;
}

/** Every `byPerson` list follows the order of `people`. */
export interface InteractionStats {
  /** The longest time that still counted as a response. */
  responseMaxMin: number;
  responses: ResponseSummary;
  histogram: ResponseBucket[];
  /** 24 entries, by the hour of the message being answered. */
  byHour: HourResponses[];
  /** Conversation sessions among the selected people. */
  sessions: number;
  longestRun: Run | null;
  /** The longest-lasting part of a run without a silence longer than the session gap. */
  longestStreak: Run | null;
  /** The 90th percentile of reply word counts. */
  longReplyWords: number;
  people: PersonInteractions[];
}

export interface MarkCount {
  mark: string;
  count: number;
}

export interface PersonComparison {
  participantId: number;
  messages: number;
  messageShare: number;
  words: number;
  avgChars: number;
  avgWords: number;
  uniqueWords: number;
  emoji: number;
  uniqueEmoji: number;
  emojiDiversity: number;
  emojiShare: number;
  punctuation: MarkCount[];
  responses: number;
  responseAvgMinutes: number;
  responseMedianMinutes: number | null;
  initiated: number;
  initiationShare: number;
  doubleTexts: number;
  doubleTextShare: number;
  questions: number;
  questionShare: number;
  media: MediaCounts;
  mediaTotal: number;
  links: number;
  peakHour: number | null;
}

export interface ComparisonStats {
  people: PersonComparison[];
  /** `[person][hour]`: the part of that person's messages sent in each hour. */
  hourlyShare: number[][];
  /** `[person][weekday]`, Sunday first. */
  weekdayShare: number[][];
}

export interface MessageRecord {
  participantId: number;
  sortKey: number;
  minute: number;
  value: number;
  /** The start of the message's text. */
  preview: string;
}

export interface DayRecord {
  /** Days since 1970-01-01. */
  day: number;
  value: number;
  sortKey: number;
}

/** A month (`year * 12 + month0`) or a year. */
export interface PeriodRecord {
  period: number;
  value: number;
  sortKey: number;
}

export interface DayWordRecord {
  day: number;
  word: string;
  count: number;
  sortKey: number;
}

/** Each record is `null` when nothing in the period qualifies. */
export interface RecordStats {
  longestMessage: MessageRecord | null;
  shortestMessage: MessageRecord | null;
  mostEmojiMessage: MessageRecord | null;
  mostMessagesDay: DayRecord | null;
  mostWordsDay: DayRecord | null;
  mostMediaDay: DayRecord | null;
  mostActiveMonth: PeriodRecord | null;
  mostActiveYear: PeriodRecord | null;
  topWordDay: DayWordRecord | null;
  longestConversation: SessionInfo | null;
  longestSilence: Gap | null;
  fastestResponse: Response | null;
  slowestResponse: Response | null;
  mostConsecutive: Run | null;
  longestStreak: Run | null;
}

/**
 * The messages behind a statistic. Days count from 1970-01-01, weekdays from Sunday = 0,
 * and months are `year * 12 + month0`, as in the statistics results.
 */
export type DrillQuery =
  | { kind: "day"; day: number }
  /** `weekday` limits an hour to one weekday, for heatmap cells. */
  | { kind: "hour"; hour: number; weekday?: number | null }
  | { kind: "weekday"; weekday: number }
  | { kind: "month"; month: number }
  | { kind: "year"; year: number }
  | { kind: "session"; firstSortKey: number; lastSortKey: number }
  /** Any spelling that counts as the word ("soooo" for "so"). */
  | { kind: "word"; word: string }
  /** Consecutive words within one message. */
  | { kind: "phrase"; phrase: string }
  | { kind: "emoji"; emoji: string }
  | { kind: "category"; category: WordCategory }
  /** Replies that took `min..=max` minutes. */
  | { kind: "responseBucket"; min: number; max: number }
  /** Every selected message in the filter; used to list one person's messages. */
  | { kind: "messages" }
  /** Character counts. `max` is null for the open last bucket. */
  | { kind: "lengthBucket"; min: number; max: number | null }
  /** Word counts. `max` is null for the open last bucket. */
  | { kind: "wordBucket"; min: number; max: number | null }
  | { kind: "capitalization"; pattern: "lower" | "capitalized" | "upper" | "mixed" }
  /** Replies to a message sent during `hour`. */
  | { kind: "responseHour"; hour: number }
  | { kind: "sessionEdge"; edge: "start" | "end" }
  | { kind: "questions" }
  | { kind: "doubleTexts" }
  | { kind: "replyLength"; length: "short" | "long" }
  /** Hours of the day from `from` through `to`. */
  | { kind: "hourSpan"; from: number; to: number }
  | { kind: "weekdays"; weekdays: number[] }
  | { kind: "daySpan"; firstDay: number; lastDay: number }
  | { kind: "hasText" }
  | { kind: "hasEmoji" }
  | { kind: "hasMedia" }
  | { kind: "hasLink" };

/** A conversation session with the messages each selected person wrote in it. */
export interface SessionSummary extends SessionInfo {
  byPerson: number[];
}

export interface SessionList {
  /** The order of every `byPerson` list. */
  people: number[];
  /** In time order. */
  sessions: SessionSummary[];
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
