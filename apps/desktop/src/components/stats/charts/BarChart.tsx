// SPDX-License-Identifier: AGPL-3.0-or-later

import { compact, useWidth } from "./useWidth";

export interface BarSeries {
  name: string;
  /** Tailwind fill class, for example from `seriesFill`. */
  fill: string;
}

export interface BarGroup {
  label: string;
  /** One value per series. */
  values: number[];
  /** Tooltip heading; defaults to the label. */
  title?: string;
}

interface Props {
  groups: BarGroup[];
  series: BarSeries[];
  height?: number;
  format?: (value: number) => string;
  /** Pixels each axis label needs; labels are skipped so they don't overlap. */
  labelWidth?: number;
  onSelect?: (index: number) => void;
}

export const TOTAL_FILL = "fill-indigo-500 dark:fill-indigo-400";

const LEFT = 36;
const BOTTOM = 18;
const TOP = 6;

/** Grouped vertical bars: one group per label, one bar per series. */
export function BarChart({ groups, series, height = 160, format = compact, labelWidth = 34, onSelect }: Props) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const max = Math.max(1, ...groups.flatMap((g) => g.values));
  const plotW = Math.max(0, width - LEFT);
  const plotH = height - BOTTOM - TOP;
  const slot = groups.length ? plotW / groups.length : 0;
  const pad = Math.min(slot * 0.2, 6);
  const barW = Math.max(1, (slot - pad * 2) / Math.max(1, series.length));
  const labelEvery = Math.max(1, Math.ceil(labelWidth / Math.max(slot, 1)));
  const y = (v: number) => TOP + plotH - (v / max) * plotH;

  return (
    <div ref={ref} className="w-full">
      {width > 0 && (
        <svg width={width} height={height} className="block">
          {[0, 0.5, 1].map((f) => (
            <g key={f}>
              <line x1={LEFT} x2={width} y1={y(max * f)} y2={y(max * f)} className="stroke-zinc-200 dark:stroke-zinc-800" />
              <text x={LEFT - 4} y={y(max * f) + 3} textAnchor="end" className="fill-zinc-500 text-[10px]">
                {format(max * f)}
              </text>
            </g>
          ))}
          {groups.map((g, i) => (
            <g key={i} className={onSelect ? "cursor-pointer" : undefined} onClick={onSelect ? () => onSelect(i) : undefined}>
              <rect x={LEFT + i * slot} y={TOP} width={slot} height={plotH} className="fill-transparent hover:fill-zinc-500/10" />
              {g.values.map((v, s) => (
                <rect key={s} x={LEFT + i * slot + pad + s * barW} y={y(v)} width={Math.max(1, barW - 1)} height={Math.max(0, TOP + plotH - y(v))} rx={1} className={series[s]?.fill}>
                  <title>{`${g.title ?? g.label}${series.length > 1 ? ` · ${series[s]?.name}` : ""}: ${format(v)}`}</title>
                </rect>
              ))}
              {i % labelEvery === 0 && (
                <text x={LEFT + i * slot + slot / 2} y={height - 4} textAnchor="middle" className="fill-zinc-500 text-[10px]">
                  {g.label}
                </text>
              )}
            </g>
          ))}
        </svg>
      )}
    </div>
  );
}

/** Coloured dots with series names, for charts with more than one series. */
export function Legend({ items }: { items: { name: string; color: string }[] }) {
  return (
    <div className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-xs text-zinc-500">
      {items.map((item) => (
        <span key={item.name} className="flex items-center gap-1.5">
          <span className={`h-2.5 w-2.5 rounded-full ${item.color}`} />
          {item.name}
        </span>
      ))}
    </div>
  );
}
