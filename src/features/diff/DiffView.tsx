import { useEffect, useRef, useState } from "react";
import { DiffEditor } from "@monaco-editor/react";
import type { editor } from "monaco-editor";
import { api, errText } from "../../api/git";
import type { DiffRequest, FileContent } from "../../api/types";
import { Icon } from "../../components/Icon";
import { frontModal } from "../../components/layers";
import { useStore } from "../../store";
import { languageForPath } from "./monacoSetup";
import { useEditorTheme } from "../../theme/theme";
import { annotateRequest } from "./requests";
import { usePartialDiff } from "../partial/usePartialDiff";

type Loaded = { left: FileContent; right: FileContent } | { error: string } | null;

const revLabel = (rev: string | null, isRight: boolean) =>
  rev === null ? (isRight ? "Your version" : "(none)") : rev === "HEAD" ? "HEAD" : rev.slice(0, 8);

function fmtSize(n: number) { return n > 1048576 ? `${(n / 1048576).toFixed(1)} MB` : `${Math.round(n / 1024)} KB`; }

export function DiffView({ req }: { req: DiffRequest }) {
  const repo = useStore((s) => s.repo)!;
  const version = useStore((s) => s.version);
  const [data, setData] = useState<Loaded>(null);
  const [sideBySide, setSideBySide] = useState(true);
  const [count, setCount] = useState(0);
  const [cur, setCur] = useState(0);
  const ed = useRef<editor.IStandaloneDiffEditor | null>(null);
  const editorTheme = useEditorTheme();
  useEffect(() => () => {
    const e = ed.current;
    const m = e?.getModel();
    try { e?.setModel(null); } catch { /* widget already disposed */ }
    m?.original.dispose();
    m?.modified.dispose();
    ed.current = null;
  }, []);

  // working-tree diffs follow the file on disk; commit diffs never change
  const reloadKey = req.rightRev === null ? version : 0;
  useEffect(() => {
    let alive = true;
    const left: Promise<FileContent> = req.leftRev === null ? Promise.resolve({ type: "Missing" }) : api.fileContent(repo, req.leftRev, req.leftPath ?? req.path);
    Promise.all([left, api.fileContent(repo, req.rightRev, req.path)])
      .then(([l, r]) => { if (alive) setData({ left: l, right: r }); })
      .catch((e) => { if (alive) setData({ error: errText(e) }); });
    return () => { alive = false; };
  }, [repo, req.path, req.leftPath, req.leftRev, req.rightRev, reloadKey]);

  // partial commit: change-block / line checkboxes for local changes of a modified file
  const partial = usePartialDiff(req, reloadKey, data);

  const nav = (dir: "next" | "previous") => {
    const e = ed.current;
    if (!e) return;
    e.goToDiff(dir);
    const changes = e.getLineChanges() ?? [];
    const line = e.getModifiedEditor().getPosition()?.lineNumber ?? 0;
    const idx = changes.findIndex((c) => line >= c.modifiedStartLineNumber && line <= Math.max(c.modifiedStartLineNumber, c.modifiedEndLineNumber));
    setCur(idx + 1);
  };

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "F7" && !frontModal()) { e.preventDefault(); nav(e.shiftKey ? "previous" : "next"); }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });

  let body: React.ReactNode;
  if (!data) body = <div className="muted" style={{ padding: 16 }}>Loading…</div>;
  else if ("error" in data) body = <div style={{ padding: 16, color: "var(--error)" }}>{data.error}</div>;
  else {
    const special = [data.left, data.right].find((c) => c.type === "Binary" || c.type === "TooLarge");
    if (special) {
      body = (
        <div style={{ flex: 1, display: "grid", placeItems: "center" }} className="muted">
          {special.type === "Binary" ? "Binary files cannot be compared" : `File is too large to compare (${fmtSize((special as { size: number }).size)})`}
        </div>
      );
    } else {
      const text = (c: FileContent) => (c.type === "Text" ? c.text : "");
      body = (
        <DiffEditor
          theme={editorTheme}
          // the library disposes its models before resetting the widget on unmount, which throws
          // "TextModel got disposed before DiffEditorWidget model got reset"; we dispose them ourselves
          keepCurrentOriginalModel
          keepCurrentModifiedModel
          original={text(data.left)}
          modified={text(data.right)}
          language={languageForPath(req.path)}
          onMount={(e) => {
            ed.current = e;
            partial.attach(e);
            const update = () => { setCount(e.getLineChanges()?.length ?? 0); };
            e.onDidUpdateDiff(update);
            update();
          }}
          options={{
            readOnly: true, originalEditable: false, renderSideBySide: sideBySide, automaticLayout: true,
            fontFamily: "JetBrains Mono, SF Mono, Menlo, Consolas, monospace", fontSize: 13, lineHeight: 20,
            minimap: { enabled: false }, scrollBeyondLastLine: false, renderOverviewRuler: true,
            ignoreTrimWhitespace: false, renderIndicators: true, diffWordWrap: "off", stickyScroll: { enabled: false },
            hideUnchangedRegions: { enabled: false }, useInlineViewWhenSpaceIsLimited: false,
            ...partial.options,
          }}
        />
      );
    }
  }

  const loaded = data && !("error" in data) ? data : null;
  return (
    <div style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0 }}>
      <div style={{ height: 34, display: "flex", alignItems: "center", gap: 4, padding: "0 8px", borderBottom: "1px solid var(--border)", background: "var(--panel)", flexShrink: 0 }}>
        <button className="icon-btn" title="Previous Difference (Shift+F7)" onClick={() => nav("previous")}><Icon name="arrowUp" /></button>
        <button className="icon-btn" title="Next Difference (F7)" onClick={() => nav("next")}><Icon name="arrowDown" /></button>
        <select value={sideBySide ? "side" : "unified"} onChange={(e) => setSideBySide(e.target.value === "side")} style={{ height: 24, marginLeft: 6 }}>
          <option value="side">Side-by-side viewer</option>
          <option value="unified">Unified viewer</option>
        </select>
        <span className="muted" style={{ marginLeft: 10 }}>
          {count === 0 ? (loaded ? "No differences" : "") : cur > 0 ? `${cur} of ${count} differences` : `${count} difference${count === 1 ? "" : "s"}`}
        </span>
        {partial.active && (
          <span className="muted" style={{ marginLeft: 12, fontSize: 12 }}
            title="Click the checkbox next to a change to include it in the commit, or the marker next to a line to toggle that line">
            Select changes to commit{partial.state === "partial" ? " · some selected" : partial.state === "none" ? " · none selected" : ""}
          </span>
        )}
        <span className="muted ellipsis" style={{ marginLeft: "auto" }} title={req.path}>{req.path}</span>
        {req.rightRev === null && loaded?.right.type === "Text" && req.leftRev !== null && (
          <button className="btn" style={{ height: 24, marginLeft: 8 }} onClick={() => useStore.getState().openDiff(annotateRequest(req.path))}>Annotate</button>
        )}
      </div>
      {sideBySide && loaded && (
        <div style={{ display: "flex", height: 26, alignItems: "center", fontSize: 12, borderBottom: "1px solid var(--border)", flexShrink: 0 }} className="muted">
          <div style={{ flex: 1, paddingLeft: 12 }} className="ellipsis">{revLabel(req.leftRev, false)}{req.leftPath && req.leftPath !== req.path ? ` — ${req.leftPath}` : ""}{loaded.left.type === "Missing" ? " (file did not exist)" : ""}</div>
          <div style={{ flex: 1, paddingLeft: 12 }} className="ellipsis">{revLabel(req.rightRev, true)}{loaded.right.type === "Missing" ? " (deleted)" : ""}</div>
        </div>
      )}
      <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>{body}</div>
    </div>
  );
}
