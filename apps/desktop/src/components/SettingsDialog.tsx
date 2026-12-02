// SPDX-License-Identifier: AGPL-3.0-or-later

import { useState, type ReactNode } from "react";
import { formatSample } from "../lib/format";
import { LANGUAGES, TIME_STYLES, computerTimeZone, setDisplaySettings, timeZoneGroups, useDisplaySettings } from "../lib/settings";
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
      <TimezoneSection selected={timeZone} />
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

function TimezoneSection({ selected }: { selected: string | null }) {
  const [query, setQuery] = useState(selected ?? "");
  const q = query.trim().toLowerCase();
  const groups = timeZoneGroups()
    .map((group) => ({ ...group, zones: group.zones.filter((zone) => !q || zone.toLowerCase().includes(q)) }))
    .filter((group) => group.zones.length > 0);
  const choose = (timeZone: string | null) => {
    setDisplaySettings({ timeZone });
    setQuery(timeZone ?? "");
  };

  return (
    <section className="mt-5">
      <h3 className="mb-2 text-sm font-semibold">Timezone</h3>
      <p className="mb-3 text-xs text-zinc-500">Message times and statistics use this timezone. Automatic follows this computer.</p>
      <input
        className="w-full rounded-md bg-zinc-100 px-2 py-2 text-sm outline-none dark:bg-zinc-900"
        value={query}
        placeholder={`Automatic · ${computerTimeZone()}`}
        aria-label="Search timezones"
        onChange={(e) => setQuery(e.target.value)}
      />
      <div className="mt-2 max-h-48 overflow-y-auto rounded-md border border-zinc-200 dark:border-zinc-700">
        <ZoneRow selected={selected === null} onClick={() => choose(null)}>
          Automatic · {computerTimeZone()}
        </ZoneRow>
        {groups.map((group) => (
          <div key={group.region}>
            <div className="px-2 pt-2 text-[11px] font-medium tracking-wide text-zinc-400 uppercase">{group.region}</div>
            {group.zones.map((zone) => (
              <ZoneRow key={zone} selected={selected === zone} onClick={() => choose(zone)}>
                {zone}
              </ZoneRow>
            ))}
          </div>
        ))}
        {groups.length === 0 && <p className="px-2 py-2 text-xs text-zinc-500">No matches</p>}
      </div>
    </section>
  );
}

function ZoneRow({ selected, onClick, children }: { selected: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button
      type="button"
      className={`block w-full px-2 py-1.5 text-left text-sm ${selected ? "bg-indigo-50 text-indigo-700 dark:bg-indigo-500/15 dark:text-indigo-300" : "hover:bg-zinc-50 dark:hover:bg-zinc-800"}`}
      onClick={onClick}
    >
      {children}
    </button>
  );
}
