// SPDX-License-Identifier: AGPL-3.0-or-later

import { seriesText } from "../../../lib/format";

export interface CloudWord {
  word: string;
  total: number;
  /** One count per person, in the order of `people`. */
  byPerson: number[];
}

interface Props {
  words: CloudWord[];
  /** Participant ids, for colours; with more than one, each word takes the colour of its most frequent user. */
  people: number[];
  names: string[];
  minSize?: number;
  maxSize?: number;
  onSelect?: (word: string) => void;
}

const SINGLE = "text-indigo-600 dark:text-indigo-400";

/** Biggest words in the middle, smaller ones alternating to either side. */
function centred<T>(sorted: T[]): T[] {
  const left: T[] = [];
  const right: T[] = [];
  sorted.forEach((item, i) => (i % 2 ? left : right).push(item));
  return [...left.reverse(), ...right];
}

/** Words in a wrapped line, sized by the square root of their count. */
export function WordCloud({ words, people, names, minSize = 12, maxSize = 40, onSelect }: Props) {
  const max = Math.max(1, ...words.map((w) => w.total));
  const sorted = [...words].sort((a, b) => b.total - a.total);
  return (
    <div className="flex flex-wrap items-baseline justify-center gap-x-3 gap-y-1 px-2 py-3 leading-tight">
      {centred(sorted).map((w) => {
        const top = w.byPerson.indexOf(Math.max(...w.byPerson));
        const color = people.length > 1 && top >= 0 ? seriesText(people[top]) : SINGLE;
        const size = minSize + (maxSize - minSize) * Math.sqrt(w.total / max);
        const title = [`${w.word}: ${w.total.toLocaleString()}`, ...(people.length > 1 ? w.byPerson.map((c, i) => `${names[i]}: ${c.toLocaleString()}`) : [])].join("\n");
        return (
          <button
            key={w.word}
            type="button"
            className={`${color} rounded px-0.5 font-medium hover:bg-zinc-500/10 ${onSelect ? "cursor-pointer" : "cursor-default"}`}
            style={{ fontSize: `${size.toFixed(1)}px`, opacity: 0.6 + 0.4 * Math.sqrt(w.total / max) }}
            title={title}
            onClick={onSelect ? () => onSelect(w.word) : undefined}
          >
            {w.word}
          </button>
        );
      })}
    </div>
  );
}
