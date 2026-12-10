import type { GraphRow } from "../../api/types";

export const LANE_W = 14;
export const ROW_H = 24;
export const PALETTE = ["#4a8af4", "#5fb865", "#e0b05c", "#b189f5", "#d5756c", "#3fb6b0", "#e58ac3", "#9aa35a"];
const color = (c: number) => PALETTE[c % PALETTE.length];
const x = (lane: number) => lane * LANE_W + LANE_W / 2 + 2;

export function graphWidth(rows: (GraphRow | undefined)[]): number {
  let max = 0;
  for (const r of rows) {
    if (!r) continue;
    max = Math.max(max, r.lane);
    for (const e of r.edgesUp) max = Math.max(max, e.fromLane, e.toLane);
    for (const e of r.edgesDown) max = Math.max(max, e.fromLane, e.toLane);
  }
  return Math.min(max + 1, 24) * LANE_W + 6;
}

export function GraphCell({ row, width, isHead }: { row: GraphRow; width: number; isHead: boolean }) {
  const mid = ROW_H / 2;
  return (
    <svg width={width} height={ROW_H} style={{ flexShrink: 0, display: "block" }}>
      {row.edgesUp.map((e, i) => (
        <line key={"u" + i} x1={x(e.fromLane)} y1={0} x2={x(e.toLane)} y2={mid} stroke={color(e.color)} strokeWidth={1.6} />
      ))}
      {row.edgesDown.map((e, i) => (
        <line key={"d" + i} x1={x(e.fromLane)} y1={mid} x2={x(e.toLane)} y2={ROW_H} stroke={color(e.color)} strokeWidth={1.6} />
      ))}
      <circle cx={x(row.lane)} cy={mid} r={isHead ? 4.5 : 3.6} fill={isHead ? "var(--panel)" : color(row.color)} stroke={color(row.color)} strokeWidth={isHead ? 2 : 0} />
    </svg>
  );
}
