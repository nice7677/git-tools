import type { CSSProperties } from "react";

const P: Record<string, string> = {
  commit: "M8 2.5a5.5 5.5 0 1 0 0 11a5.5 5.5 0 0 0 0-11z M5.5 8.2l1.8 1.8l3.4-3.6",
  push: "M8 13V3.5 M4.2 7.2L8 3.4l3.8 3.8",
  update: "M8 3v9.5 M4.2 8.8L8 12.6l3.8-3.8",
  fetch: "M3 8a5 5 0 0 1 9-3 M13 8a5 5 0 0 1-9 3 M12 2.5V5.2H9.3 M4 13.5V10.8h2.7",
  branch: "M5 3v10 M5 13a1.5 1.5 0 1 0 0 .01 M5 3a1.5 1.5 0 1 0 0 .01 M11 5a1.5 1.5 0 1 0 0 .01 M11 6.5c0 3-6 2.5-6 5",
  chevronDown: "M4.5 6.5L8 10l3.5-3.5",
  chevronRight: "M6.5 4.5L10 8l-3.5 3.5",
  folder: "M2 4.5h4l1.5 1.5H14v6.5H2z",
  file: "M4 2h5l3 3v9H4z M9 2v3h3",
  close: "M4.5 4.5l7 7 M11.5 4.5l-7 7",
  search: "M7 3a4 4 0 1 0 0 8a4 4 0 0 0 0-8z M10 10l3.5 3.5",
  refresh: "M13 8a5 5 0 1 1-1.5-3.6 M13 2.5v3h-3",
  rollback: "M4 6h6a3 3 0 0 1 0 6H6 M6.5 3.5L4 6l2.5 2.5",
  diff: "M5 2.5v6 M2 5.5h6 M8 11.5h6 M11 2v11",
  plus: "M8 3v10 M3 8h10",
  trash: "M3 4.5h10 M6 4.5V3h4v1.5 M4.5 4.5l.7 8.5h5.6l.7-8.5",
  copy: "M5.5 5.5h7v7h-7z M3.5 10.5v-7h7",
  terminal: "M2.5 3.5h11v9h-11z M4.5 6.5l2 1.5-2 1.5 M8 10h3",
  git: "M8 1.8l6.2 6.2L8 14.2L1.8 8z M8 5v6 M8 5a.8.8 0 1 0 0 .01",
  log: "M3 3.5h10 M3 8h10 M3 12.5h10",
  arrowUp: "M8 12V4 M5 7l3-3 3 3",
  arrowDown: "M8 4v8 M5 9l3 3 3-3",
  settings: "M8 5.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 0 0 0-5z M8 1.5v2 M8 12.5v2 M1.5 8h2 M12.5 8h2 M3.4 3.4l1.4 1.4 M11.2 11.2l1.4 1.4 M3.4 12.6l1.4-1.4 M11.2 4.8l1.4-1.4",
  tag: "M2.5 2.5h5l6 6-5 5-6-6z M5 5a.5.5 0 1 0 0 .01",
  expand: "M4 6l4 4 4-4",
  collapseAll: "M4 9.5L8 6l4 3.5 M4 13l4-3.5 4 3.5",
  expandAll: "M4 3l4 3.5L12 3 M4 6.5l4 3.5 4-3.5",
  menu: "M2.5 4h11 M2.5 8h11 M2.5 12h11",
  check: "M3.5 8.5l3 3 6-7",
  warning: "M8 2l6.5 11.5h-13z M8 6.5v3.5 M8 12v.01",
  info: "M8 1.8a6.2 6.2 0 1 0 0 12.4a6.2 6.2 0 0 0 0-12.4z M8 7.2v4.3 M8 5v.01",
};

export type IconName = keyof typeof P;

export function Icon({ name, size = 16, color, style }: { name: IconName; size?: number; color?: string; style?: CSSProperties }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none"
      strokeWidth={1.3} strokeLinecap="round" strokeLinejoin="round" style={{ flexShrink: 0, stroke: color ?? "currentColor", ...style }}>
      <path d={P[name]} />
    </svg>
  );
}
