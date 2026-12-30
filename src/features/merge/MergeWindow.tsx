import { useEffect, useMemo, useRef, useState } from "react";
import Editor from "@monaco-editor/react";
import type { editor } from "monaco-editor";
import { api, errText } from "../../api/git";
import type { ConflictVersions } from "../../api/types";
import { Icon } from "../../components/Icon";
import { useLayer } from "../../components/useLayer";
import { confirmDialog, useStore } from "../../store";
import { languageForPath, monaco } from "../diff/monacoSetup";
import { chosenText, Choice, parseDiff3, resultText, Segment, withFileEnds } from "./diff3";
import { forEditor, restoreEndings } from "./lineEndings";
import { reportResolved, sideLabels } from "./opActions";
import { resolving, useResolving } from "./resolving";
import { useEditorTheme } from "../../theme/theme";

const EDITOR_OPTS: editor.IStandaloneEditorConstructionOptions = {
  fontFamily: "JetBrains Mono, SF Mono, Menlo, Consolas, monospace", fontSize: 13, lineHeight: 20,
  minimap: { enabled: false }, scrollBeyondLastLine: false, automaticLayout: true, glyphMargin: false, stickyScroll: { enabled: false },
  // or it offers to remove characters that are part of the file
  unusualLineTerminators: "off",
};

const editableSides = (s: { ours: string; base: string; theirs: string }) => ({ ours: forEditor(s.ours), base: forEditor(s.base), theirs: forEditor(s.theirs) });
const editableSegment = (s: Segment): Segment =>
  s.kind === "common" ? { ...s, text: forEditor(s.text) } : { kind: s.kind, ...editableSides(s), atEnd: s.atEnd && editableSides(s.atEnd) };

export function MergeWindow() {
  const path = useStore((s) => s.mergeFile);
  const repo = useStore((s) => s.repo);
  const op = useStore((s) => s.op);
  const { setMergeFile, notify, refresh } = useStore.getState();
  const busy = useResolving((s) => s.busy);
  const [v, setV] = useState<ConflictVersions | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [current, setCurrent] = useState(0);
  const [resolved, setResolved] = useState<boolean[]>([]);
  const center = useRef<editor.IStandaloneCodeEditor | null>(null);
  const left = useRef<editor.IStandaloneCodeEditor | null>(null);
  const right = useRef<editor.IStandaloneCodeEditor | null>(null);
  const decoIds = useRef<string[]>([]);
  const visual = useRef<editor.IEditorDecorationsCollection | null>(null);
  const editorTheme = useEditorTheme();
  const sideDecos = useRef<{ l?: editor.IEditorDecorationsCollection; r?: editor.IEditorDecorationsCollection }>({});

  useEffect(() => {
    setV(null); setErr(null); setCurrent(0);
    visual.current = null;
    decoIds.current = [];
    if (!path || !repo) return;
    api.conflictVersions(repo, path).then(setV).catch((e) => setErr(errText(e)));
  }, [path, repo]);

  /** with the line endings of the file; the editor gets `editable` */
  const segments = useMemo(() => (v ? withFileEnds(parseDiff3(v.merged), v) : []), [v]);
  const conflicts = useMemo(() => segments.filter((s) => s.kind === "conflict") as Extract<(typeof segments)[number], { kind: "conflict" }>[], [segments]);
  const editable = useMemo(() => segments.map(editableSegment), [segments]);
  const editableConflicts = useMemo(() => editable.filter((s) => s.kind === "conflict"), [editable]);
  const initial = useMemo(() => resultText(editable, conflicts.map(() => null)), [editable, conflicts]);
  const choices = useRef<Choice[]>([]);
  useEffect(() => { setResolved(conflicts.map(() => false)); choices.current = conflicts.map(() => null); }, [conflicts]);
  const resolvedRef = useRef<boolean[]>([]);
  resolvedRef.current = resolved;

  // no Escape: it would throw away what was merged so far
  const layer = useRef<HTMLDivElement>(null);
  useLayer(layer, { open: !!path && !!repo, modal: true });

  if (!path || !repo) return null;
  const labels = sideLabels(op);
  const close = () => setMergeFile(null);
  const lang = languageForPath(path);

  // tracking decorations hold each conflict's exact text range; visual decorations are derived from them
  const trackRange = (i: number) => {
    const model = center.current?.getModel();
    const id = decoIds.current[i];
    return model && id ? model.getDecorationRange(id) : null;
  };
  const refreshVisual = (res: boolean[]) => {
    const ed = center.current;
    if (!ed) return;
    const decos: editor.IModelDeltaDecoration[] = decoIds.current.map((_, i) => {
      const r = trackRange(i) ?? new monaco.Range(1, 1, 1, 1);
      const empty = r.startLineNumber === r.endLineNumber && r.startColumn === r.endColumn;
      const endLine = !empty && r.endColumn === 1 && r.endLineNumber > r.startLineNumber ? r.endLineNumber - 1 : r.endLineNumber;
      const ok = res[i];
      return {
        range: new monaco.Range(r.startLineNumber, 1, endLine, 1),
        options: {
          isWholeLine: true,
          className: empty ? (ok ? "merge-empty-resolved" : "merge-empty-conflict") : ok ? "merge-resolved" : "merge-conflict",
          linesDecorationsClassName: ok ? "merge-gutter-resolved" : "merge-gutter-conflict",
          overviewRuler: { color: ok ? "#5fb865" : "#d5756c", position: monaco.editor.OverviewRulerLane.Full },
        },
      };
    });
    if (visual.current) visual.current.set(decos); else visual.current = ed.createDecorationsCollection(decos);
  };
  const initTracking = () => {
    const model = center.current?.getModel();
    if (!model) return;
    decoIds.current = model.deltaDecorations([], initial.offsets.map((o) => {
      const a = model.getPositionAt(o.from), b = model.getPositionAt(o.to);
      return { range: new monaco.Range(a.lineNumber, a.column, b.lineNumber, b.column), options: { stickiness: monaco.editor.TrackedRangeStickiness.NeverGrowsWhenTypingAtEdges } };
    }));
  };

  const highlightSides = (i: number) => {
    const c = editableConflicts[i];
    if (!c) return;
    const mark = (ed: editor.IStandaloneCodeEditor | null, text: string, key: "l" | "r") => {
      const model = ed?.getModel();
      if (!ed || !model) return;
      sideDecos.current[key]?.clear();
      const idx = text ? model.getValue().indexOf(text) : -1;
      if (idx < 0) return;
      const a = model.getPositionAt(idx), b = model.getPositionAt(idx + text.length);
      const range = new monaco.Range(a.lineNumber, 1, Math.max(a.lineNumber, b.column === 1 ? b.lineNumber - 1 : b.lineNumber), 1);
      sideDecos.current[key] = ed.createDecorationsCollection([{ range, options: { isWholeLine: true, className: "merge-side" } }]);
      ed.revealLineInCenter(a.lineNumber);
    };
    mark(left.current, chosenText(c, "ours"), "l");
    mark(right.current, chosenText(c, "theirs"), "r");
  };

  const go = (i: number) => {
    if (!conflicts.length) return;
    const n = (i + conflicts.length) % conflicts.length;
    setCurrent(n);
    const r = trackRange(n);
    if (r) center.current!.revealLineInCenter(r.startLineNumber);
    highlightSides(n);
  };

  const apply = (choice: Choice) => {
    const ed = center.current, model = ed?.getModel();
    const r = trackRange(current);
    if (!ed || !model || !r) return;
    const text = chosenText(editableConflicts[current], choice);
    const from = model.getOffsetAt(r.getStartPosition());
    ed.executeEdits("merge", [{ range: r, text }]);
    choices.current[current] = choice;
    const a = model.getPositionAt(from), b = model.getPositionAt(from + text.length);
    decoIds.current = model.deltaDecorations(decoIds.current, decoIds.current.map((_, i) => ({
      range: i === current ? new monaco.Range(a.lineNumber, a.column, b.lineNumber, b.column) : (trackRange(i) ?? new monaco.Range(1, 1, 1, 1)),
      options: { stickiness: monaco.editor.TrackedRangeStickiness.NeverGrowsWhenTypingAtEdges },
    })));
    const res = resolved.map((x, i) => (i === current ? true : x));
    setResolved(res);
    refreshVisual(res);
    const next = res.findIndex((x, i) => !x && i > current);
    const any = next >= 0 ? next : res.findIndex((x) => !x);
    if (any >= 0) go(any);
  };

  const acceptWhole = async (side: "ours" | "theirs") => {
    if (!await confirmDialog("Accept " + (side === "ours" ? labels.ours : labels.theirs), "Replace the whole result with this side?", { okLabel: "Accept" })) return;
    await resolving(async () => {
      try {
        const left = await api.acceptSide(repo, [path], side);
        if (left.length) reportResolved(left); else notify("success", `Resolved ${path}`);
        close();
      } catch (e) { notify("error", "Resolve failed", errText(e)); }
    }, refresh);
  };

  const save = async () => {
    const model = center.current?.getModel();
    if (!v || !model) return;
    const edited = model.getValue(monaco.editor.EndOfLinePreference.LF, true);
    const content = restoreEndings(edited, resultText(segments, choices.current).text, [v.ours ?? "", v.theirs ?? "", v.base ?? ""]);
    const left = resolved.filter((x) => !x).length;
    if (left > 0 && !await confirmDialog("Unresolved Conflicts", `${left} conflict${left === 1 ? " is" : "s are"} not resolved yet (they keep the base text).\nSave the result and mark the file as resolved?`, { okLabel: "Save and Finish" })) return;
    await resolving(async () => {
      try { await api.resolveConflict(repo, path, content); notify("success", `Resolved ${path}`); close(); } catch (e) { notify("error", "Save failed", errText(e)); }
    }, refresh);
  };

  const unresolved = resolved.filter((x) => !x).length;
  const column = (title: string, children: React.ReactNode) => (
    <div style={{ flex: 1, display: "flex", flexDirection: "column", minWidth: 0, borderRight: "1px solid var(--border)" }}>
      <div className="muted ellipsis" style={{ height: 26, display: "flex", alignItems: "center", padding: "0 10px", fontSize: 12, borderBottom: "1px solid var(--border)" }}>{title}</div>
      <div style={{ flex: 1, minHeight: 0 }}>{children}</div>
    </div>
  );

  return (
    <div ref={layer} data-layer tabIndex={-1} style={{ position: "fixed", inset: 0, background: "var(--overlay)", display: "grid", placeItems: "center", outline: "none" }}>
      <div style={{ width: "calc(100vw - 40px)", height: "calc(100vh - 40px)", background: "var(--panel)", border: "1px solid var(--border-strong)", borderRadius: 10, display: "flex", flexDirection: "column", overflow: "hidden", boxShadow: "0 16px 48px var(--shadow)" }}>
        <div style={{ height: 40, display: "flex", alignItems: "center", gap: 8, padding: "0 12px", borderBottom: "1px solid var(--border)" }}>
          <b>Merge Revisions for {path}</b>
          <span style={{ flex: 1 }} />
          <button className="icon-btn" title="Previous Conflict (Shift+F7)" onClick={() => go(current - 1)}><Icon name="arrowUp" /></button>
          <button className="icon-btn" title="Next Conflict (F7)" onClick={() => go(current + 1)}><Icon name="arrowDown" /></button>
          <span className="muted" style={{ minWidth: 150 }}>
            {conflicts.length === 0 ? "No conflicts" : unresolved === 0 ? "All conflicts resolved" : `Conflict ${current + 1} of ${conflicts.length} · ${unresolved} left`}
          </span>
          <button className="btn" disabled={!conflicts.length} onClick={() => apply("ours")}>Accept Yours</button>
          <button className="btn" disabled={!conflicts.length} onClick={() => apply("both")}>Accept Both</button>
          <button className="btn" disabled={!conflicts.length} onClick={() => apply("theirs")}>Accept Theirs</button>
        </div>
        {err ? <div style={{ padding: 16, color: "var(--error)" }}>{err}</div> : !v ? <div className="muted" style={{ padding: 16 }}>Loading…</div> : (
          <div style={{ flex: 1, display: "flex", minHeight: 0 }}
            onKeyDown={(e) => { if (e.key === "F7") { e.preventDefault(); go(current + (e.shiftKey ? -1 : 1)); } }}>
            {column(labels.ours, <Editor theme={editorTheme} language={lang} value={forEditor(v.ours ?? "")} options={{ ...EDITOR_OPTS, readOnly: true }} onMount={(e) => { left.current = e; highlightSides(0); }} />)}
            {column("Result", <Editor theme={editorTheme} language={lang} defaultValue={initial.text} options={EDITOR_OPTS}
              onMount={(e) => {
                center.current = e;
                // the default differs by system for a text of one line
                e.getModel()?.setEOL(monaco.editor.EndOfLineSequence.LF);
                initTracking();
                const res = conflicts.map(() => false);
                refreshVisual(res);
                e.onDidChangeModelContent(() => refreshVisual(resolvedRef.current));
                setTimeout(() => go(0), 50);
              }} />)}
            {column(labels.theirs, <Editor theme={editorTheme} language={lang} value={forEditor(v.theirs ?? "")} options={{ ...EDITOR_OPTS, readOnly: true }} onMount={(e) => { right.current = e; highlightSides(0); }} />)}
          </div>
        )}
        <div style={{ height: 48, display: "flex", alignItems: "center", gap: 8, padding: "0 12px", borderTop: "1px solid var(--border)" }}>
          <button className="btn" disabled={busy} onClick={() => acceptWhole("ours")}>Accept Left</button>
          <button className="btn" disabled={busy} onClick={() => acceptWhole("theirs")}>Accept Right</button>
          <span style={{ flex: 1 }} />
          <button className="btn" onClick={close}>Cancel</button>
          <button className="btn primary" disabled={!v || busy} onClick={save}>Apply</button>
        </div>
      </div>
    </div>
  );
}
