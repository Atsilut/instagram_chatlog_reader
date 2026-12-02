// SPDX-License-Identifier: AGPL-3.0-or-later

import { useWidth } from "./useWidth";

/** Zero, then four intensity steps. Written out so Tailwind keeps the classes. */
export const LEVELS = ["fill-zinc-100 dark:fill-zinc-800", "fill-indigo-500/25", "fill-indigo-500/50", "fill-indigo-500/75", "fill-indigo-500"];
export const LEVEL_SWATCHES = ["bg-zinc-100 dark:bg-zinc-800", "bg-indigo-500/25", "bg-indigo-500/50", "bg-indigo-500/75", "bg-indigo-500"];

interface Props {
  /** `[weekday][hour]` with Sunday first, as the backend returns it. */
  matrix: number[][];
  /** Weekday indices (Sunday = 0) in display order. */
  rowOrder: number[];
  /** Labels for the rows, in display order. */
  rowLabels: string[];
  hourLabel: (hour: number) => string;
  /** `weekday` is Sunday = 0; only called for cells with messages. */
  onSelect?: (weekday: number, hour: number) => void;
}

const LEFT = 34;
const TOP = 14;
const GAP = 2;

/** Messages by weekday and hour; darker cells had more messages. */
export function Heatmap({ matrix, rowOrder, rowLabels, hourLabel, onSelect }: Props) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const max = Math.max(1, ...matrix.flat());
  const cell = Math.max(4, Math.min(26, (width - LEFT) / 24 - GAP));
  const height = TOP + rowOrder.length * (cell + GAP);
  const level = (v: number) => (v === 0 ? 0 : Math.min(4, Math.ceil((v / max) * 4)));

  return (
    <div ref={ref} className="w-full">
      {width > 0 && (
        <svg width={width} height={height} className="block">
          {[0, 6, 12, 18].map((h) => (
            <text key={h} x={LEFT + h * (cell + GAP)} y={10} className="fill-zinc-500 text-[10px]">
              {hourLabel(h)}
            </text>
          ))}
          {rowOrder.map((wd, r) => (
            <g key={wd}>
              <text x={LEFT - 6} y={TOP + r * (cell + GAP) + cell / 2 + 3} textAnchor="end" className="fill-zinc-500 text-[10px]">
                {rowLabels[r]}
              </text>
              {matrix[wd].map((v, h) => (
                <rect
                  key={h}
                  x={LEFT + h * (cell + GAP)}
                  y={TOP + r * (cell + GAP)}
                  width={cell}
                  height={cell}
                  rx={2}
                  className={`${LEVELS[level(v)]}${onSelect && v > 0 ? " cursor-pointer" : ""}`}
                  onClick={onSelect && v > 0 ? () => onSelect(wd, h) : undefined}
                >
                  <title>{`${rowLabels[r]} ${hourLabel(h)}: ${v.toLocaleString()}`}</title>
                </rect>
              ))}
            </g>
          ))}
        </svg>
      )}
    </div>
  );
}
