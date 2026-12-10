import { useRef, type ReactNode } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import type { CommitInfo } from "../../api/types";
import { formatDate } from "../log/format";

const ROW_H = 24;

/** Virtualized commit table (hash, subject, author, date) with single selection by hash. */
export function CommitList<T>(props: {
  rows: T[];
  commitOf: (t: T) => CommitInfo;
  selected: string | null;
  onSelect: (hash: string) => void;
  onOpen?: (t: T) => void;
  onContextMenu?: (e: React.MouseEvent, t: T) => void;
  /** extra content after the subject (e.g. the file's path at that revision) */
  extra?: (t: T) => ReactNode;
  emptyText: string;
}) {
  const { rows, commitOf, selected, onSelect } = props;
  const scrollRef = useRef<HTMLDivElement>(null);
  const virt = useVirtualizer({ count: rows.length, getScrollElement: () => scrollRef.current, estimateSize: () => ROW_H, overscan: 20 });

  const onKey = (e: React.KeyboardEvent) => {
    const cur = rows.findIndex((r) => commitOf(r).hash === selected);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const next = Math.max(0, Math.min(rows.length - 1, cur + (e.key === "ArrowDown" ? 1 : -1)));
      if (rows[next]) { onSelect(commitOf(rows[next]).hash); virt.scrollToIndex(next); }
    } else if (e.key === "Enter" && cur >= 0) {
      props.onOpen?.(rows[cur]);
    }
  };

  if (!rows.length) return <div className="muted" style={{ flex: 1, display: "grid", placeItems: "center", padding: 16 }}>{props.emptyText}</div>;

  return (
    <div ref={scrollRef} tabIndex={0} onKeyDown={onKey} className="focus-within-sel" style={{ flex: 1, overflow: "auto", outline: "none", minHeight: 0 }}>
      <div style={{ height: virt.getTotalSize(), position: "relative", minWidth: 420 }}>
        {virt.getVirtualItems().map((vi) => {
          const t = rows[vi.index];
          const c = commitOf(t);
          return (
            <div key={c.hash} className={"row" + (c.hash === selected ? " selected" : "")}
              style={{ position: "absolute", top: 0, left: 0, right: 0, height: ROW_H, transform: `translateY(${vi.start}px)`, padding: "0 8px", gap: 0 }}
              onMouseDown={() => onSelect(c.hash)}
              onDoubleClick={() => props.onOpen?.(t)}
              onContextMenu={(e) => { onSelect(c.hash); props.onContextMenu?.(e, t); }}>
              <span className="mono muted" style={{ width: 72, flexShrink: 0, fontSize: 12 }}>{c.shortHash}</span>
              <span style={{ flex: 1, display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}>
                <span className="ellipsis" style={{ flexShrink: 1, minWidth: 40 }} title={c.subject}>{c.subject}</span>
                {props.extra?.(t)}
              </span>
              <span className="ellipsis muted" style={{ width: 140, paddingLeft: 12, flexShrink: 0 }}>{c.authorName}</span>
              <span className="muted" style={{ width: 128, paddingLeft: 8, flexShrink: 0, textAlign: "right" }}>{formatDate(c.authorTime)}</span>
            </div>
          );
        })}
      </div>
    </div>
  );
}
