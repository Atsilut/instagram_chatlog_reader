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
}

interface Props {
  /** Evenly spaced values, oldest first. */
  values: number[];
  /** Label for the value at an index, used on the axis and when hovering. */
  label: (index: number) => string;
  /** Thinner lines drawn over `values`, which then becomes a thick neutral total line. */
  lines?: LineSeries[];
  height?: number;
  format?: (value: number) => string;
  onSelect?: (index: number) => void;
}

const LEFT = 36;
const BOTTOM = 18;
const TOP = 18;
const TICKS = 6;

/** A filled line over time; hovering shows the nearest value. */
export function LineChart({ values, label, lines = [], height = 180, format = compact, onSelect }: Props) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const [hover, setHover] = useState<number | null>(null);
  const max = Math.max(1, ...values, ...lines.flatMap((l) => l.values));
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
  const hoverText = (i: number) =>
    split ? `${label(i)}: ${format(values[i])} (${lines.map((l) => `${l.name} ${format(l.values[i] ?? 0)}`).join(" · ")})` : `${label(i)}: ${format(values[i])}`;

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
              <circle cx={x(hover)} cy={y(values[hover])} r={3} className={split ? "fill-zinc-700 dark:fill-zinc-200" : "fill-indigo-500 dark:fill-indigo-400"} />
              <text x={width} y={11} textAnchor="end" className="fill-zinc-700 text-[11px] font-medium dark:fill-zinc-200">
                {hoverText(hover)}
              </text>
            </g>
          )}
        </svg>
      )}
    </div>
  );
}
