// SPDX-License-Identifier: AGPL-3.0-or-later

import type { ParticipantInfo, ThreadSummary } from "../api";
import { getDisplaySettings, type AppLanguage, type TimeStyle } from "./settings";

export const SEQ_PER_MINUTE = 10_000;

// Export times are wall-clock times without a timezone, stored as if UTC. Formatting
// in UTC shows them exactly as Instagram printed them.
const LOCALE: Record<AppLanguage, string> = { en: "en", ko: "ko", ja: "ja", es: "es" };

export const minuteDate = (tsMinute: number) => new Date(tsMinute * 60_000);
export const dayNumber = (tsMinute: number) => Math.floor(tsMinute / 1440);
export const sortKeyMinute = (sortKey: number) => Math.floor(sortKey / SEQ_PER_MINUTE);

type DateParts = Record<string, string>;

function dateParts(date: Date, language: AppLanguage, timeStyle: TimeStyle): DateParts {
  const parts: DateParts = {};
  for (const part of new Intl.DateTimeFormat(LOCALE[language], {
    weekday: "long",
    year: "numeric",
    month: "numeric",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
    hourCycle: timeStyle === "uk" ? "h23" : "h12",
    timeZone: "UTC",
  }).formatToParts(date)) {
    if (part.type !== "literal") parts[part.type] = part.value;
  }
  return parts;
}

function clock(parts: DateParts): string {
  const time = `${parts.hour}:${parts.minute}`;
  if (!parts.dayPeriod) return time;
  return /^[A-Za-z]/.test(parts.dayPeriod) ? `${time} ${parts.dayPeriod}` : `${parts.dayPeriod} ${time}`;
}

function dateText(parts: DateParts, style: TimeStyle, language: AppLanguage, withYear: boolean): string {
  const month = parts.month.padStart(2, "0");
  const day = parts.day.padStart(2, "0");
  const { year } = parts;
  if (style === "kr" && language === "ko") {
    return withYear ? `${year}년 ${Number(month)}월 ${Number(day)}일` : `${Number(month)}월 ${Number(day)}일`;
  }
  if (style === "kr" && language === "ja") {
    return withYear ? `${year}年${Number(month)}月${Number(day)}日` : `${Number(month)}月${Number(day)}日`;
  }
  if (style === "kr") return withYear ? `${year}. ${month}. ${day}.` : `${month}. ${day}.`;
  if (style === "us") return withYear ? `${month}/${day}/${year}` : `${month}/${day}`;
  return withYear ? `${day}/${month}/${year}` : `${day}/${month}`;
}

/** The local wall clock now, in the same "minutes as if UTC" form as message times. */
function nowMinute(): number {
  const now = new Date();
  return Math.floor((now.getTime() - now.getTimezoneOffset() * 60_000) / 60_000);
}

function sameYear(a: Date, b: Date) {
  return a.getUTCFullYear() === b.getUTCFullYear();
}

/** Chat timeline date, such as "16 Jan 2025". The search date picker stays numeric. */
function timelineDate(date: Date, language: AppLanguage, style: TimeStyle, withYear: boolean): string {
  const month = new Intl.DateTimeFormat(LOCALE[language], { month: "short", timeZone: "UTC" }).format(date);
  const day = date.getUTCDate();
  const year = date.getUTCFullYear();
  if (language === "ko") {
    if (style === "us") return withYear ? `${month} ${day}일, ${year}년` : `${month} ${day}일`;
    if (style === "kr") return withYear ? `${year}년 ${month} ${day}일` : `${month} ${day}일`;
    return withYear ? `${day}일 ${month} ${year}년` : `${day}일 ${month}`;
  }
  if (language === "ja") {
    const named = month.endsWith("月") ? month : `${month}月`;
    if (style === "us") return withYear ? `${named}${day}日、${year}年` : `${named}${day}日`;
    if (style === "kr") return withYear ? `${year}年${named}${day}日` : `${named}${day}日`;
    return withYear ? `${day}日${named}${year}年` : `${day}日${named}`;
  }
  if (style === "us") return withYear ? `${month} ${day}, ${year}` : `${month} ${day}`;
  if (style === "kr") return withYear ? `${year} ${month} ${day}` : `${month} ${day}`;
  return withYear ? `${day} ${month} ${year}` : `${day} ${month}`;
}

function rendered(tsMinute: number, withDate: boolean, withYear: boolean, withWeekday: boolean): string {
  const { language, timeStyle } = getDisplaySettings();
  const date = minuteDate(tsMinute);
  const time = clock(dateParts(date, language, timeStyle));
  if (!withDate) return time;
  const text = timelineDate(date, language, timeStyle, withYear);
  const weekday = dateParts(date, language, timeStyle).weekday;
  const dated = withWeekday && weekday ? `${weekday}, ${text}` : text;
  return `${dated}, ${time}`;
}

/** Message time: only the time for today, month and day for this year, the full date otherwise. */
export function formatStamp(tsMinute: number): string {
  const now = nowMinute();
  if (dayNumber(tsMinute) === dayNumber(now)) return rendered(tsMinute, false, false, false);
  return rendered(tsMinute, true, !sameYear(minuteDate(tsMinute), minuteDate(now)), false);
}

export const formatFullStamp = (tsMinute: number) => rendered(tsMinute, true, true, false);

/** Day separator: weekday and the full date, without the time. */
export function formatDay(tsMinute: number): string {
  const { language, timeStyle } = getDisplaySettings();
  const date = minuteDate(tsMinute);
  const text = timelineDate(date, language, timeStyle, true);
  const weekday = dateParts(date, language, timeStyle).weekday;
  return weekday ? `${weekday}, ${text}` : text;
}

/** Chat list date: the time for today, month and day for this year, the full date otherwise. */
export function formatListDate(tsMinute: number): string {
  const now = nowMinute();
  if (dayNumber(tsMinute) === dayNumber(now)) return rendered(tsMinute, false, false, false);
  const { language, timeStyle } = getDisplaySettings();
  return timelineDate(minuteDate(tsMinute), language, timeStyle, !sameYear(minuteDate(tsMinute), minuteDate(now)));
}

/** A chosen calendar day, written with the current language and time style. `iso` is `YYYY-MM-DD`. */
export function formatCalendarDate(iso: string): string {
  const [y, m, d] = iso.split("-").map(Number);
  if (!y || !m || !d) return iso;
  const { language, timeStyle } = getDisplaySettings();
  const parts = dateParts(new Date(Date.UTC(y, m - 1, d, 12)), language, timeStyle);
  return dateText(parts, timeStyle, language, true);
}

/** Empty date-field hint in the same numeric order the time style uses. */
export function calendarPlaceholder(language: AppLanguage, timeStyle: TimeStyle): string {
  if (timeStyle === "kr" && language === "ko") return "YYYY년 M월 D일";
  if (timeStyle === "kr" && language === "ja") return "YYYY年M月D日";
  if (timeStyle === "kr") return "YYYY. MM. DD.";
  if (timeStyle === "us") return "MM/DD/YYYY";
  return "DD/MM/YYYY";
}

/** Sunday is 0. The US week starts on Sunday; the others start on Monday. */
export const weekStartsOn = (timeStyle: TimeStyle) => (timeStyle === "us" ? 0 : 1);

export function weekdayLabels(language: AppLanguage, timeStyle: TimeStyle): string[] {
  const fmt = new Intl.DateTimeFormat(LOCALE[language], { weekday: "short", timeZone: "UTC" });
  const sundayFirst = Array.from({ length: 7 }, (_, i) => fmt.format(new Date(Date.UTC(2023, 0, 1 + i))));
  const start = weekStartsOn(timeStyle);
  return [...sundayFirst.slice(start), ...sundayFirst.slice(0, start)];
}

/** Month heading for the date field, in the language's own year-and-month form. */
export function calendarMonthTitle(year: number, monthIndex: number, language: AppLanguage, _timeStyle: TimeStyle): string {
  return new Intl.DateTimeFormat(LOCALE[language], { year: "numeric", month: "long", timeZone: "UTC" }).format(new Date(Date.UTC(year, monthIndex, 1)));
}

/** A fixed afternoon, so the settings screen can show what a style looks like. */
export function formatSample(language: AppLanguage, timeStyle: TimeStyle): string {
  const date = new Date(Date.UTC(2025, 6, 18, 14, 15));
  return `${timelineDate(date, language, timeStyle, true)}, ${clock(dateParts(date, language, timeStyle))}`;
}

/** A span of whole minutes, such as "45 min", "2h 5m" or "3d 4h". Exports have minute precision. */
export function formatDuration(minutes: number): string {
  if (minutes < 1) return "under 1 min";
  if (minutes < 60) return `${minutes} min`;
  if (minutes < 1440) {
    const h = Math.floor(minutes / 60);
    const m = minutes % 60;
    return m ? `${h}h ${m}m` : `${h}h`;
  }
  const d = Math.floor(minutes / 1440);
  const h = Math.floor((minutes % 1440) / 60);
  return h ? `${d}d ${h}h` : `${d}d`;
}

/** A time of day (minutes after midnight) in the current clock style. */
export function formatMinuteOfDay(minuteOfDay: number): string {
  const { language, timeStyle } = getDisplaySettings();
  return clock(dateParts(minuteDate(minuteOfDay), language, timeStyle));
}

/** A short hour label for chart axes, such as "3 PM" or "15". */
export function formatHour(hour: number): string {
  const { language, timeStyle } = getDisplaySettings();
  return new Intl.DateTimeFormat(LOCALE[language], { hour: "numeric", hourCycle: timeStyle === "uk" ? "h23" : "h12", timeZone: "UTC" }).format(
    new Date(Date.UTC(1970, 0, 1, hour)),
  );
}

/** A day number (days since 1970-01-01) as a timeline date with the year. */
export function formatDayNumber(day: number): string {
  const { language, timeStyle } = getDisplaySettings();
  return timelineDate(minuteDate(day * 1440), language, timeStyle, true);
}

/** A month index (`year * 12 + month0`), such as "Jul 2025". */
export function formatMonthIndex(index: number, withYear = true): string {
  const { language } = getDisplaySettings();
  const date = new Date(Date.UTC(Math.floor(index / 12), index % 12, 1));
  return new Intl.DateTimeFormat(LOCALE[language], { month: "short", ...(withYear ? { year: "numeric" } : {}), timeZone: "UTC" }).format(date);
}

export function personName(p: ParticipantInfo | undefined): string {
  if (!p) return "Unknown";
  return p.alias ?? p.displayName;
}

/** One-to-one chats are titled with the other person (or their alias). */
export function threadTitle(t: ThreadSummary): string {
  if (t.kind === "direct") {
    const other = t.participants.find((p) => !p.isOwner);
    if (other) return personName(other);
  }
  return t.title;
}

export function initials(name: string): string {
  const letters = Array.from(name.trim()).filter((c) => /\p{L}|\p{N}/u.test(c));
  return (letters[0] ?? "?").toUpperCase();
}

const PALETTE = ["bg-rose-500", "bg-amber-500", "bg-emerald-500", "bg-sky-500", "bg-violet-500", "bg-fuchsia-500", "bg-teal-500"];
/** Same order as PALETTE; written out so Tailwind keeps the classes. */
const FILLS = ["fill-rose-500", "fill-amber-500", "fill-emerald-500", "fill-sky-500", "fill-violet-500", "fill-fuchsia-500", "fill-teal-500"];

export function avatarColor(seed: number): string {
  return PALETTE[Math.abs(seed) % PALETTE.length];
}

const STROKES = ["stroke-rose-500", "stroke-amber-500", "stroke-emerald-500", "stroke-sky-500", "stroke-violet-500", "stroke-fuchsia-500", "stroke-teal-500"];
const TEXTS = ["text-rose-500", "text-amber-500", "text-emerald-500", "text-sky-500", "text-violet-500", "text-fuchsia-500", "text-teal-500"];

/** SVG fill for a person's chart series, matching their avatar colour. */
export function seriesFill(participantId: number): string {
  return FILLS[Math.abs(participantId) % FILLS.length];
}

/** SVG line colour for a person's chart series, matching their avatar colour. */
export function seriesStroke(participantId: number): string {
  return STROKES[Math.abs(participantId) % STROKES.length];
}

/** Text colour matching a person's avatar colour. */
export function seriesText(participantId: number): string {
  return TEXTS[Math.abs(participantId) % TEXTS.length];
}

export function previewText(t: ThreadSummary): string {
  switch (t.lastKind) {
    case "media":
      return "Sent an attachment";
    case "share":
      return "Shared a post";
    case "like":
      return "Liked a message";
    case "reaction_notice":
      return t.lastText ?? "Reacted to a message";
    case "empty":
      return "Unsupported message";
    default:
      return (t.lastText ?? "").replace(/\s+/g, " ");
  }
}

export function hostOf(url: string): string {
  try {
    return new URL(url).host.replace(/^www\./, "");
  } catch {
    return url;
  }
}
