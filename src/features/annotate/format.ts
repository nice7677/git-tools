import type { BlameLine } from "../../api/types";

const p2 = (n: number) => String(n).padStart(2, "0");

export const isUncommitted = (l: BlameLine) => /^0+$/.test(l.hash);

/** IntelliJ-style annotation: "2026-01-03  Lee". */
export function blameLabel(l: BlameLine): string {
  if (isUncommitted(l)) return "Not Committed Yet";
  const d = new Date(l.time * 1000);
  return `${d.getFullYear()}-${p2(d.getMonth() + 1)}-${p2(d.getDate())}  ${l.author}`;
}

/** 0 (oldest) … 1 (newest) for coloring the annotation gutter. */
export function ageShade(time: number, min: number, max: number): number {
  if (max <= min) return 1;
  return Math.max(0, Math.min(1, (time - min) / (max - min)));
}
