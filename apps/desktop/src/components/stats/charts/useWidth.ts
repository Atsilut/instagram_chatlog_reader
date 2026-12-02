// SPDX-License-Identifier: AGPL-3.0-or-later

import { useLayoutEffect, useRef, useState } from "react";

/**
 * The rendered width of an element in pixels, kept up to date as it resizes. A hidden
 * element keeps its last width, so a page shown again has the same height at once.
 */
export function useWidth<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const update = (w: number) => w > 0 && setWidth(Math.floor(w));
    update(el.getBoundingClientRect().width);
    const observer = new ResizeObserver(([entry]) => update(entry.contentRect.width));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  return [ref, width] as const;
}

/** A compact number for axes: 950, 1.2k, 34k, 1.5M. */
export function compact(value: number): string {
  if (Math.abs(value) < 1000) return String(Math.round(value * 10) / 10);
  if (Math.abs(value) < 1_000_000) return `${Math.round(value / 100) / 10}k`;
  return `${Math.round(value / 100_000) / 10}M`;
}
