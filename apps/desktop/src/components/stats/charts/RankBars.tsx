// SPDX-License-Identifier: AGPL-3.0-or-later

import type { BarSeries } from "./BarChart";
import { compact, useWidth } from "./useWidth";

export interface RankRow {
  label: string;
  /** One value per series, stacked left to right. */
  values: number[];
  /** Tooltip heading; defaults to the label. */
  title?: string;
}

interface Props {
  rows: RankRow[];
  series: BarSeries[];
  /** Pixels for the labels on the left. */
  labelWidth?: number;
  rowHeight?: number;
  /** Class for the label text, for example a larger size for emoji. */
  labelClass?: string;
  format?: (value: number) => string;
  onSelect?: (index: number) => void;
}

const VALUE_WIDTH = 44;
const GAP = 8;

/** Keeps a label within about `width` pixels, cutting whole characters. */
function fit(label: string, width: number): string {
  const chars = Array.from(label);
  const room = Math.max(2, Math.floor(width / 7));
  return chars.length > room ? `${chars.slice(0, room - 1).join("")}…` : label;
}

/** Horizontal bars, one row per label, stacked by series and ranked as given. */
export function RankBars({ rows, series, labelWidth = 72, rowHeight = 22, labelClass = "text-xs", format = compact, onSelect }: Props) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const totals = rows.map((r) => r.values.reduce((a, b) => a + b, 0));
  const max = Math.max(1, ...totals);
  const plotW = Math.max(0, width - labelWidth - GAP - VALUE_WIDTH);
  const barH = Math.max(4, rowHeight - 8);

  return (
    <div ref={ref} className="w-full">
      {width > 0 && (
        <svg width={width} height={rows.length * rowHeight} className="block">
          {rows.map((r, i) => {
            const top = i * rowHeight;
            let x = labelWidth + GAP;
            return (
              <g key={i} className={onSelect ? "cursor-pointer" : undefined} onClick={onSelect ? () => onSelect(i) : undefined}>
                <rect x={0} y={top} width={width} height={rowHeight} className="fill-transparent hover:fill-zinc-500/10" />
                <text x={labelWidth} y={top + rowHeight / 2} textAnchor="end" dominantBaseline="central" className={`fill-zinc-700 dark:fill-zinc-200 ${labelClass}`}>
                  <title>{r.title ?? r.label}</title>
                  {fit(r.label, labelWidth)}
                </text>
                {r.values.map((v, s) => {
                  const w = (v / max) * plotW;
                  const bar = (
                    <rect key={s} x={x} y={top + (rowHeight - barH) / 2} width={Math.max(0, w)} height={barH} className={series[s]?.fill}>
                      <title>{`${r.title ?? r.label}${series.length > 1 ? ` · ${series[s]?.name}` : ""}: ${format(v)}`}</title>
                    </rect>
                  );
                  x += w;
                  return bar;
                })}
                <text x={x + 4} y={top + rowHeight / 2} dominantBaseline="central" className="fill-zinc-500 text-[10px] tabular-nums">
                  {format(totals[i])}
                </text>
              </g>
            );
          })}
        </svg>
      )}
    </div>
  );
}
