// SPDX-License-Identifier: AGPL-3.0-or-later

import { useState, type ReactNode } from "react";
import { formatSample } from "../lib/format";
import { LANGUAGES, TIME_STYLES, computerTimeZone, countryOfZone, setDisplaySettings, timeZoneCountries, useDisplaySettings, type AppLanguage } from "../lib/settings";
import { Modal } from "./Modal";

interface Props {
  onClose: () => void;
}

/** Language chooses month and weekday names. Time style chooses the date order and clock. */
export function SettingsDialog({ onClose }: Props) {
  const { language, timeStyle, timeZone } = useDisplaySettings();

  return (
    <Modal title="Settings" onClose={onClose} wide>
      <section>
        <h3 className="mb-2 text-sm font-semibold">Language</h3>
        <p className="mb-3 text-xs text-zinc-500">Weekday names, and morning and afternoon. The rest of the app stays in English.</p>
        <div className="grid grid-cols-2 gap-2">
          {LANGUAGES.map((item) => (
            <Choice key={item.id} selected={language === item.id} onClick={() => setDisplaySettings({ language: item.id })}>
              {item.label}
            </Choice>
          ))}
        </div>
      </section>
      <section className="mt-5">
        <h3 className="mb-2 text-sm font-semibold">Time</h3>
        <p className="mb-3 text-xs text-zinc-500">How dates and times are written. Today's messages still show only the time.</p>
        <div className="grid grid-cols-2 gap-2">
          {TIME_STYLES.map((item) => (
            <Choice key={item.id} selected={timeStyle === item.id} onClick={() => setDisplaySettings({ timeStyle: item.id })}>
              <span className="block">{item.label}</span>
              <span className="mt-0.5 block text-xs font-normal text-zinc-500">{formatSample(language, item.id)}</span>
            </Choice>
          ))}
        </div>
      </section>
      <TimezoneSection selected={timeZone} language={language} />
    </Modal>
  );
}

function Choice({ selected, onClick, children }: { selected: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button
      className={`rounded-xl border px-3 py-2 text-left text-sm font-medium ${
        selected ? "border-indigo-500 bg-indigo-50 text-indigo-700 dark:bg-indigo-500/15 dark:text-indigo-300" : "border-zinc-200 hover:bg-zinc-50 dark:border-zinc-700 dark:hover:bg-zinc-800"
      }`}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

function TimezoneSection({ selected, language }: { selected: string | null; language: AppLanguage }) {
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState<Set<string>>(() => {
    const code = countryCodeOf(selected, language);
    return new Set(code ? [code] : []);
  });
  const q = query.trim().toLowerCase();
  const countries = timeZoneCountries(language).flatMap((country) => {
    if (!q || country.name.toLowerCase().includes(q)) return [country];
    const places = country.places.filter((place) => place.label.toLowerCase().includes(q) || place.id.toLowerCase().includes(q));
    return places.length ? [{ ...country, places }] : [];
  });
  const chosen = selected ? countryOfZone(selected, language) : null;
  const automatic = countryOfZone(computerTimeZone(), language);
  const choose = (timeZone: string | null) => {
    setDisplaySettings({ timeZone });
    setQuery("");
    const code = countryCodeOf(timeZone, language);
    if (code) setOpen((current) => new Set(current).add(code));
  };
  const toggle = (code: string) => {
    setOpen((current) => {
      const next = new Set(current);
      if (next.has(code)) next.delete(code);
      else next.add(code);
      return next;
    });
  };

  return (
    <section className="mt-5">
      <h3 className="mb-2 text-sm font-semibold">Timezone</h3>
      <p className="mb-3 text-xs text-zinc-500">
        {chosen ? `${chosen.country} · ${chosen.place}` : `Automatic · ${automatic ? `${automatic.country} · ${automatic.place}` : computerTimeZone()}`}
      </p>
      <input
        className="w-full rounded-md bg-zinc-100 px-2 py-2 text-sm outline-none dark:bg-zinc-900"
        value={query}
        placeholder="Search countries or cities"
        aria-label="Search timezones"
        onChange={(e) => setQuery(e.target.value)}
      />
      <div className="mt-2 max-h-56 overflow-y-auto rounded-md border border-zinc-200 dark:border-zinc-700">
        <ZoneRow selected={selected === null} onClick={() => choose(null)}>
          Automatic
        </ZoneRow>
        {countries.map((country) => {
          const expanded = q !== "" || open.has(country.code);
          return (
            <div key={country.code}>
              <button
                type="button"
                className="flex w-full items-center gap-2 px-2 py-1.5 text-left text-sm font-medium hover:bg-zinc-50 dark:hover:bg-zinc-800"
                aria-expanded={expanded}
                onClick={() => toggle(country.code)}
              >
                <span className="w-3 text-xs text-zinc-400">{expanded ? "▾" : "▸"}</span>
                {country.name}
              </button>
              {expanded &&
                country.places.map((place) => (
                  <ZoneRow key={place.id} selected={selected === place.id} onClick={() => choose(place.id)} indented>
                    {place.label}
                  </ZoneRow>
                ))}
            </div>
          );
        })}
        {countries.length === 0 && <p className="px-2 py-2 text-xs text-zinc-500">No matches</p>}
      </div>
    </section>
  );
}

function countryCodeOf(zone: string | null, language: AppLanguage): string | undefined {
  if (!zone) return undefined;
  return timeZoneCountries(language).find((country) => country.places.some((place) => place.id === zone))?.code;
}

function ZoneRow({ selected, onClick, indented = false, children }: { selected: boolean; onClick: () => void; indented?: boolean; children: ReactNode }) {
  return (
    <button
      type="button"
      className={`block w-full py-1.5 text-left text-sm ${indented ? "pr-2 pl-7" : "px-2"} ${selected ? "bg-indigo-50 text-indigo-700 dark:bg-indigo-500/15 dark:text-indigo-300" : "hover:bg-zinc-50 dark:hover:bg-zinc-800"}`}
      onClick={onClick}
    >
      {children}
    </button>
  );
}
