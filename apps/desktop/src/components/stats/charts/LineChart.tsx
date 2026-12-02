// SPDX-License-Identifier: AGPL-3.0-or-later

import { useState } from "react";
import { compact, useWidth } from "./useWidth";

/** An extra line drawn over the main one, such as one person's share of the total. */
export interface LineSeries {
  name: string;
  /** Same length as `values`. */
  values: number[];
  /** Tailwind stroke class, for example from `seriesStroke`. */
  stroke: string;
  /** Matching fill class for the hover dot, for example from `seriesFill`. */
  fill?: string;
  /** Matching text class for the hover readout, for example from `seriesText`. */
  text?: string;
}

interface Props {
  /** Evenly spaced values, oldest first. */
  values: number[];
  /** Label for the value at an index, used on the axis and when hovering. */
  label: (index: number) => string;
  /** Thinner lines drawn over `values`, which then becomes a thick neutral total line. */
  lines?: LineSeries[];
  /** What the thick line is called in the hover readout when `lines` are drawn. */
  totalName?: string;
  height?: number;
  format?: (value: number) => string;
  /** Extra text for the hovered point, such as the day's first and last message. */
  detail?: (index: number) => string | undefined;
  onSelect?: (index: number) => void;
}

const LEFT = 36;
const BOTTOM = 18;
const TOP = 18;
const TICKS = 6;

/** A filled line over time; hovering shows the nearest value. */
export function LineChart({ values, label, lines = [], totalName = "Total", height = 180, format = compact, detail, onSelect }: Props) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const [hover, setHover] = useState<number | null>(null);
  const peak = Math.max(0, ...values, ...lines.flatMap((l) => l.values));
  const max = peak > 0 ? peak : 1;
  const plotW = Math.max(0, width - LEFT);
  const plotH = height - BOTTOM - TOP;
  const step = values.length > 1 ? plotW / (values.length - 1) : 0;
  const x = (i: number) => LEFT + (values.length > 1 ? i * step : plotW / 2);
  const y = (v: number) => TOP + plotH - (v / max) * plotH;
  const path = (vs: number[]) => vs.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`).join("");
  const line = path(values);
  const area = values.length ? `${line}L${x(values.length - 1).toFixed(1)},${TOP + plotH}L${x(0).toFixed(1)},${TOP + plotH}Z` : "";
  const tickCount = Math.min(TICKS, values.length);
  const ticks =
    tickCount < 2 ? (values.length ? [0] : []) : [...new Set(Array.from({ length: tickCount }, (_, k) => Math.round((k * (values.length - 1)) / (tickCount - 1))))];
  const split = lines.length > 0;

  const indexAt = (clientX: number, rect: DOMRect) => {
    if (values.length < 2) return values.length ? 0 : null;
    const i = Math.round((clientX - rect.left - LEFT) / step);
    return Math.min(values.length - 1, Math.max(0, i));
  };

  return (
    <div ref={ref} className="w-full">
      {width > 0 && (
        <svg
          width={width}
          height={height}
          className={`block ${onSelect ? "cursor-pointer" : ""}`}
          onMouseMove={(e) => setHover(indexAt(e.clientX, e.currentTarget.getBoundingClientRect()))}
          onMouseLeave={() => setHover(null)}
          onClick={() => hover !== null && onSelect?.(hover)}
        >
          {[0, 0.5, 1].map((f) => (
            <g key={f}>
              <line x1={LEFT} x2={width} y1={y(max * f)} y2={y(max * f)} className="stroke-zinc-200 dark:stroke-zinc-800" />
              <text x={LEFT - 4} y={y(max * f) + 3} textAnchor="end" className="fill-zinc-500 text-[10px]">
                {format(max * f)}
              </text>
            </g>
          ))}
          <path d={area} className={split ? "fill-zinc-500/10" : "fill-indigo-500/15"} />
          <path
            d={line}
            fill="none"
            strokeWidth={split ? 2.5 : 1.5}
            strokeLinejoin="round"
            className={split ? "stroke-zinc-700 dark:stroke-zinc-200" : "stroke-indigo-500 dark:stroke-indigo-400"}
          />
          {lines.map((l) => (
            <path key={l.name} d={path(l.values)} fill="none" strokeWidth={1.25} strokeLinejoin="round" className={l.stroke} />
          ))}
          {ticks.map((i) => (
            <text key={i} x={x(i)} y={height - 4} textAnchor={i === 0 ? "start" : i === values.length - 1 ? "end" : "middle"} className="fill-zinc-500 text-[10px]">
              {label(i)}
            </text>
          ))}
          {hover !== null && (
            <g pointerEvents="none">
              <line x1={x(hover)} x2={x(hover)} y1={TOP} y2={TOP + plotH} className="stroke-zinc-400 dark:stroke-zinc-600" strokeDasharray="2 2" />
              {lines.map((l) => (
                <circle key={l.name} cx={x(hover)} cy={y(l.values[hover] ?? 0)} r={2.5} className={l.fill ?? "fill-zinc-500"} />
              ))}
              <circle cx={x(hover)} cy={y(values[hover])} r={3} className={split ? "fill-zinc-700 dark:fill-zinc-200" : "fill-indigo-500 dark:fill-indigo-400"} />
              {!split && (
                <text x={width} y={11} textAnchor="end" className="fill-zinc-700 text-[11px] font-medium dark:fill-zinc-200">
                  {`${label(hover)}: ${format(values[hover])}${detail?.(hover) ? ` · ${detail(hover)}` : ""}`}
                </text>
              )}
            </g>
          )}
        </svg>
      )}
      {split && (
        <div className="mt-1 flex min-h-4 flex-wrap items-baseline gap-x-3 text-xs tabular-nums text-zinc-500">
          {hover === null ? (
            <span>Hover over the chart to read each value.</span>
          ) : (
            <>
              <span className="font-medium text-zinc-700 dark:text-zinc-200">
                {label(hover)}
                {detail?.(hover) ? ` · ${detail(hover)}` : ""}
              </span>
              <span>
                {totalName} {format(values[hover])}
              </span>
              {lines.map((l) => (
                <span key={l.name} className={l.text}>
                  {l.name} {format(l.values[hover] ?? 0)}
                </span>
              ))}
            </>
          )}
        </div>
      )}
    </div>
  );
}
