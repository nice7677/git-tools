import { Icon } from "../../components/Icon";
import { isMac, modKey, useStore } from "../../store";
import { DiffView } from "./DiffView";
import { AnnotateView } from "../annotate/AnnotateView";
import { ext } from "../../extensions";

function EmptyEditor() {
  const alt = isMac ? "⌘" : "Alt+";
  const hints: [string, string][] = [
    ["Commit", `${modKey}K`],
    ["Push", isMac ? "⇧⌘K" : "Ctrl+Shift+K"],
    ["Update Project", `${modKey}T`],
    ["Commit tool window", `${alt}0`],
    ["Git tool window", `${alt}9`],
    ["Branches", isMac ? "⌃⇧`" : "Ctrl+Shift+`"],
  ];
  return (
    <div style={{ flex: 1, display: "grid", placeItems: "center" }}>
      <div style={{ display: "grid", gridTemplateColumns: "auto auto", gap: "10px 20px", fontSize: 14 }}>
        {hints.map(([a, k]) => [<div key={a} className="muted" style={{ textAlign: "right" }}>{a}</div>, <div key={a + k} style={{ color: "var(--accent-hover)" }}>{k}</div>])}
      </div>
    </div>
  );
}

export function DiffTabs() {
  const diffs = useStore((s) => s.diffs);
  const active = useStore((s) => s.activeDiff);
  const { closeDiff, setActiveDiff } = useStore.getState();
  if (!diffs.length) return <EmptyEditor />;
  return (
    <div style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0 }}>
      <div style={{ display: "flex", height: 34, background: "var(--bg)", borderBottom: "1px solid var(--border)", overflowX: "auto", flexShrink: 0 }}>
        {diffs.map((d, i) => (
          <div key={`${d.path}|${d.leftRev}|${d.rightRev}|${d.annotate ? 1 : 0}|${d.kind ?? ""}|${JSON.stringify(d.data ?? null)}`} title={d.path}
            onMouseDown={(e) => { if (e.button === 1) { e.preventDefault(); closeDiff(i); } else setActiveDiff(i); }}
            style={{ display: "flex", alignItems: "center", gap: 6, padding: "0 6px 0 12px", cursor: "pointer", whiteSpace: "nowrap",
              borderBottom: i === active ? "2px solid var(--accent)" : "2px solid transparent", color: i === active ? "var(--text)" : "var(--text-muted)" }}>
            <Icon name={d.annotate ? "log" : "diff"} size={14} />
            <span>{d.title}</span>
            <button className="icon-btn" style={{ height: 18, minWidth: 18, padding: 0 }} onMouseDown={(e) => e.stopPropagation()} onClick={() => closeDiff(i)}>
              <Icon name="close" size={12} />
            </button>
          </div>
        ))}
      </div>
      {active >= 0 && diffs[active] && (diffs[active].kind && ext.editorTabs[diffs[active].kind!]
        ? <div key={`${diffs[active].kind}|${diffs[active].path}|${JSON.stringify(diffs[active].data ?? null)}`} style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0 }}>{ext.editorTabs[diffs[active].kind!](diffs[active])}</div>
        : diffs[active].annotate
        ? <AnnotateView key={`annotate|${diffs[active].path}`} path={diffs[active].path} />
        : <DiffView key={`${diffs[active].path}|${diffs[active].leftRev}|${diffs[active].rightRev}`} req={diffs[active]} />)}
    </div>
  );
}
