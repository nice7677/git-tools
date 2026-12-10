import { useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import type { FileChange } from "../../api/types";
import { Icon } from "../../components/Icon";
import { collectFiles, TreeNode } from "./buildTree";
import { treeCheckState } from "./checkState";

interface Row { node: TreeNode; depth: number }

export const kindClass = (k: FileChange["kind"]) => "k-" + k.toLowerCase();

function Checkbox({ state, onChange }: { state: "on" | "off" | "mixed"; onChange: (v: boolean) => void }) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => { if (ref.current) ref.current.indeterminate = state === "mixed"; }, [state]);
  return (
    <input ref={ref} type="checkbox" checked={state === "on"} onClick={(e) => e.stopPropagation()} onDoubleClick={(e) => e.stopPropagation()}
      onChange={(e) => onChange(e.target.checked)} style={{ margin: 0, accentColor: "var(--accent)", width: 14, height: 14 }} />
  );
}

export function ChangesTree(props: {
  nodes: TreeNode[];
  checked?: Set<string>;
  /** files with only some of their changes selected (shown indeterminate) */
  partial?: Set<string>;
  onCheck?: (paths: string[], value: boolean) => void;
  onOpen: (c: FileChange) => void;
  onSelectionChange?: (changes: FileChange[]) => void;
  onContextMenu?: (e: React.MouseEvent, changes: FileChange[]) => void;
  emptyText?: string;
  expandSignal?: { expand: boolean; n: number };
}) {
  const { nodes, checked, onCheck } = props;
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [anchor, setAnchor] = useState<string | null>(null);
  const scrollRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!props.expandSignal) return;
    if (props.expandSignal.expand) setCollapsed(new Set());
    else {
      const all = new Set<string>();
      const walk = (n: TreeNode) => { if (n.children && n.kind === "dir") all.add(n.id); n.children?.forEach(walk); };
      nodes.forEach(walk);
      setCollapsed(all);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.expandSignal?.n]);

  const rows = useMemo(() => {
    const out: Row[] = [];
    const walk = (n: TreeNode, depth: number) => {
      out.push({ node: n, depth });
      if (n.children && !collapsed.has(n.id)) n.children.forEach((c) => walk(c, depth + 1));
    };
    nodes.forEach((n) => walk(n, 0));
    return out;
  }, [nodes, collapsed]);

  const byId = useMemo(() => new Map(rows.map((r) => [r.node.id, r.node])), [rows]);
  const selectedChanges = (sel: Set<string>) => {
    const seen = new Set<string>();
    const out: FileChange[] = [];
    for (const id of sel) {
      const n = byId.get(id);
      if (!n) continue;
      for (const c of collectFiles(n)) if (!seen.has(c.path)) { seen.add(c.path); out.push(c); }
    }
    return out;
  };

  useEffect(() => { props.onSelectionChange?.(selectedChanges(selected)); // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selected, byId]);

  const virt = useVirtualizer({ count: rows.length, getScrollElement: () => scrollRef.current, estimateSize: () => 24, overscan: 20 });

  const toggleCollapse = (id: string) => {
    const s = new Set(collapsed);
    if (s.has(id)) s.delete(id); else s.add(id);
    setCollapsed(s);
  };

  const checkState = (n: TreeNode): "on" | "off" | "mixed" => {
    if (!checked) return "off";
    return treeCheckState(collectFiles(n), checked, props.partial);
  };

  const click = (e: React.MouseEvent, id: string, index: number) => {
    if (e.shiftKey && anchor) {
      const a = rows.findIndex((r) => r.node.id === anchor);
      const [lo, hi] = a < index ? [a, index] : [index, a];
      setSelected(new Set(rows.slice(lo, hi + 1).map((r) => r.node.id)));
    } else if (e.metaKey || e.ctrlKey) {
      const s = new Set(selected);
      if (s.has(id)) s.delete(id); else s.add(id);
      setSelected(s);
      setAnchor(id);
    } else {
      setSelected(new Set([id]));
      setAnchor(id);
    }
  };

  const onKey = (e: React.KeyboardEvent) => {
    const cur = rows.findIndex((r) => selected.has(r.node.id));
    const move = (i: number) => {
      const r = rows[Math.max(0, Math.min(rows.length - 1, i))];
      if (r) { setSelected(new Set([r.node.id])); setAnchor(r.node.id); virt.scrollToIndex(rows.indexOf(r)); }
    };
    if (e.key === "ArrowDown") { e.preventDefault(); move(cur + 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); move(cur < 0 ? 0 : cur - 1); }
    else if (e.key === "ArrowLeft" && cur >= 0) {
      const n = rows[cur].node;
      if (n.children && !collapsed.has(n.id)) toggleCollapse(n.id);
    } else if (e.key === "ArrowRight" && cur >= 0) {
      const n = rows[cur].node;
      if (n.children && collapsed.has(n.id)) toggleCollapse(n.id);
    } else if (e.key === "Enter" && cur >= 0) {
      const n = rows[cur].node;
      if (n.change) props.onOpen(n.change); else if (n.children) toggleCollapse(n.id);
    } else if (e.key === " " && onCheck && selected.size) {
      e.preventDefault();
      const files = selectedChanges(selected);
      const allOn = files.every((f) => checked?.has(f.path));
      onCheck(files.map((f) => f.path), !allOn);
    }
  };

  if (nodes.length === 0) {
    return <div className="muted" style={{ flex: 1, display: "grid", placeItems: "center", padding: 16, textAlign: "center" }}>{props.emptyText ?? "No changes"}</div>;
  }

  return (
    <div ref={scrollRef} tabIndex={0} onKeyDown={onKey} className="focus-within-sel" style={{ flex: 1, overflow: "auto", outline: "none", minHeight: 0 }}>
      <div style={{ height: virt.getTotalSize(), position: "relative" }}>
        {virt.getVirtualItems().map((vi) => {
          const { node, depth } = rows[vi.index];
          const isSel = selected.has(node.id);
          const hasKids = !!node.children;
          return (
            <div key={node.id} className={"row" + (isSel ? " selected" : "")}
              style={{ position: "absolute", top: 0, left: 0, right: 0, transform: `translateY(${vi.start}px)`, paddingLeft: 4 + depth * 16 }}
              onMouseDown={(e) => { if (e.button === 0) click(e, node.id, vi.index); }}
              onDoubleClick={() => { if (node.change) props.onOpen(node.change); else if (hasKids) toggleCollapse(node.id); }}
              onContextMenu={(e) => {
                e.preventDefault();
                let sel = selected;
                if (!selected.has(node.id)) { sel = new Set([node.id]); setSelected(sel); setAnchor(node.id); }
                props.onContextMenu?.(e, selectedChanges(sel));
              }}>
              <span style={{ width: 14, display: "inline-flex", cursor: hasKids ? "pointer" : undefined }}
                onMouseDown={(e) => { if (hasKids) { e.stopPropagation(); toggleCollapse(node.id); } }}>
                {hasKids && <Icon name={collapsed.has(node.id) ? "chevronRight" : "chevronDown"} size={14} color="var(--text-muted)" />}
              </span>
              {onCheck && <Checkbox state={checkState(node)} onChange={(v) => onCheck(collectFiles(node).map((f) => f.path), v)} />}
              {node.kind === "group" && <>
                <span style={{ fontWeight: 600, marginLeft: 2 }} className={node.group === "conflicts" ? "k-conflicted" : node.group === "unversioned" ? "k-unversioned" : undefined}>{node.label}</span>
                <span className="muted" style={{ marginLeft: 6 }}>{node.count} {node.count === 1 ? "file" : "files"}</span>
              </>}
              {node.kind === "dir" && <>
                <Icon name="folder" size={15} color="var(--icon-muted)" />
                <span className="ellipsis">{node.label}</span>
                <span className="muted" style={{ marginLeft: 6 }}>{node.count} {node.count === 1 ? "file" : "files"}</span>
              </>}
              {node.kind === "file" && node.change && <>
                <Icon name="file" size={15} color="var(--icon-muted)" />
                <span className={"ellipsis " + kindClass(node.change.kind)} title={node.change.path}>{node.label}</span>
                {node.change.origPath && <span className="muted ellipsis" style={{ marginLeft: 6 }}>← {node.change.origPath}</span>}
              </>}
            </div>
          );
        })}
      </div>
    </div>
  );
}
