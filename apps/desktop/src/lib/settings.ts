// SPDX-License-Identifier: AGPL-3.0-or-later

import { useEffect, useState } from "react";
import { ZONE_COUNTRY } from "./zoneCountries";

/** Month and weekday names. */
export type AppLanguage = "en" | "ko" | "ja" | "es";
/** Date order and clock. US is month/day, Australia and the UK are day/month, Korea is year/month/day. */
export type TimeStyle = "us" | "au" | "uk" | "kr";

export interface DisplaySettings {
  language: AppLanguage;
  timeStyle: TimeStyle;
  /** IANA zone. Null follows the computer. */
  timeZone: string | null;
}

export const LANGUAGES: { id: AppLanguage; label: string }[] = [
  { id: "en", label: "English" },
  { id: "ko", label: "한국어" },
  { id: "ja", label: "日本語" },
  { id: "es", label: "Español" },
];

export const TIME_STYLES: { id: TimeStyle; label: string }[] = [
  { id: "us", label: "United States" },
  { id: "au", label: "Australia" },
  { id: "uk", label: "United Kingdom" },
  { id: "kr", label: "Korea" },
];

const LANGUAGE_KEY = "icv-language";
const TIME_KEY = "icv-time-style";
const ZONE_KEY = "icv-time-zone";

function detected(): DisplaySettings {
  const locale = navigator.language.toLowerCase();
  const language: AppLanguage = locale.startsWith("ko") ? "ko" : locale.startsWith("ja") ? "ja" : locale.startsWith("es") ? "es" : "en";
  const timeStyle: TimeStyle = locale.startsWith("ko") || locale.startsWith("ja") ? "kr" : locale.includes("-au") ? "au" : locale.includes("-gb") ? "uk" : "us";
  return { language, timeStyle, timeZone: null };
}

/** Zones this runtime can format. Empty when the list is unavailable. */
function supportedZones(): string[] {
  const intl = Intl as typeof Intl & { supportedValuesOf?: (key: string) => string[] };
  if (typeof intl.supportedValuesOf !== "function") return [];
  try {
    return intl.supportedValuesOf("timeZone");
  } catch {
    return [];
  }
}

/** A saved zone this runtime understands, or null for Automatic. */
function savedZone(): string | null {
  const saved = localStorage.getItem(ZONE_KEY);
  if (!saved) return null;
  const known = supportedZones();
  return known.length === 0 || known.includes(saved) ? saved : null;
}

/** The computer's IANA zone. */
export function computerTimeZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
}

export interface TimeZonePlace {
  /** IANA zone id, such as `Australia/Sydney`. */
  id: string;
  /** City or state, such as `Sydney`. */
  label: string;
}

export interface TimeZoneCountry {
  code: string;
  name: string;
  places: TimeZonePlace[];
}

function placeLabel(zone: string): string {
  const slash = zone.indexOf("/");
  const rest = slash === -1 ? zone : zone.slice(slash + 1);
  return rest.replace(/_/g, " ").replace(/\//g, ", ");
}

/** Countries, each with the cities and states that keep their own clock. */
export function timeZoneCountries(language: AppLanguage): TimeZoneCountry[] {
  const regionNames = new Intl.DisplayNames([language], { type: "region" });
  const supported = supportedZones();
  const zones = supported.length ? supported : Object.keys(ZONE_COUNTRY);
  const byCode = new Map<string, TimeZonePlace[]>();
  for (const zone of zones) {
    const country = ZONE_COUNTRY[zone];
    const code = country ?? (zone.includes("/") ? `area:${zone.slice(0, zone.indexOf("/"))}` : "area:Other");
    const place = { id: zone, label: placeLabel(zone) };
    const list = byCode.get(code);
    if (list) list.push(place);
    else byCode.set(code, [place]);
  }
  const countries: TimeZoneCountry[] = [];
  for (const [code, places] of byCode) {
    places.sort((a, b) => a.label.localeCompare(b.label, language));
    const name = code.startsWith("area:") ? code.slice(5) : (regionNames.of(code) ?? code);
    countries.push({ code, name, places });
  }
  countries.sort((a, b) => a.name.localeCompare(b.name, language));
  return countries;
}

/** The country and place names for a zone, when the list contains it. */
export function countryOfZone(zone: string, language: AppLanguage): { country: string; place: string } | null {
  for (const country of timeZoneCountries(language)) {
    const place = country.places.find((item) => item.id === zone);
    if (place) return { country: country.name, place: place.label };
  }
  return null;
}

function load(): DisplaySettings {
  const fallback = detected();
  const language = localStorage.getItem(LANGUAGE_KEY);
  const timeStyle = localStorage.getItem(TIME_KEY);
  return {
    language: LANGUAGES.some((l) => l.id === language) ? (language as AppLanguage) : fallback.language,
    timeStyle: TIME_STYLES.some((s) => s.id === timeStyle) ? (timeStyle as TimeStyle) : fallback.timeStyle,
    timeZone: savedZone(),
  };
}

let current = load();
const listeners = new Set<() => void>();

export function getDisplaySettings(): DisplaySettings {
  return current;
}

export function setDisplaySettings(patch: Partial<DisplaySettings>) {
  current = { ...current, ...patch };
  localStorage.setItem(LANGUAGE_KEY, current.language);
  localStorage.setItem(TIME_KEY, current.timeStyle);
  if (current.timeZone) localStorage.setItem(ZONE_KEY, current.timeZone);
  else localStorage.removeItem(ZONE_KEY);
  listeners.forEach((listener) => listener());
}

/** Re-renders the component when the language, time style, or timezone changes. */
export function useDisplaySettings(): DisplaySettings {
  const [, redraw] = useState(0);
  useEffect(() => {
    const listener = () => redraw((n) => n + 1);
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  }, []);
  return current;
}
