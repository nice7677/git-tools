import { useEffect, useMemo, useRef, useState } from "react";
import Editor from "@monaco-editor/react";
import type { editor } from "monaco-editor";
import { api, errText } from "../../api/git";
import type { BlameLine } from "../../api/types";
import { useStore } from "../../store";
import { languageForPath, monaco } from "../diff/monacoSetup";
import { ageShade, blameLabel, isUncommitted } from "./format";
import { useEditorTheme } from "../../theme/theme";

const LABEL_W = 30;

export function AnnotateView({ path }: { path: string }) {
  const repo = useStore((s) => s.repo)!;
  const version = useStore((s) => s.version);
  const [text, setText] = useState<string | null>(null);
  const [lines, setLines] = useState<BlameLine[]>([]);
  const [err, setErr] = useState<string | null>(null);
  const [hover, setHover] = useState<BlameLine | null>(null);
  const ed = useRef<editor.IStandaloneCodeEditor | null>(null);
  const decos = useRef<editor.IEditorDecorationsCollection | null>(null);
  // editor mouse handlers are registered once; read the latest lines through a ref
  const linesRef = useRef<BlameLine[]>([]);
  const editorTheme = useEditorTheme();
  linesRef.current = lines;

  useEffect(() => {
    let alive = true;
    Promise.all([api.fileContent(repo, null, path), api.blame(repo, path)]).then(([c, b]) => {
      if (!alive) return;
      if (c.type !== "Text") { setErr(c.type === "Binary" ? "Binary files cannot be annotated" : c.type === "Missing" ? "File does not exist" : "File is too large to annotate"); return; }
      setErr(null); setText(c.text); setLines(b);
    }).catch((e) => alive && setErr(errText(e)));
    return () => { alive = false; };
  }, [repo, path, version]);

  const [min, max] = useMemo(() => {
    const ts = lines.filter((l) => !isUncommitted(l)).map((l) => l.time);
    return ts.length ? [Math.min(...ts), Math.max(...ts)] : [0, 0];
  }, [lines]);

  const paint = () => {
    const e = ed.current;
    if (!e) return;
    const ds: editor.IModelDeltaDecoration[] = lines.map((l, i) => ({
      range: new monaco.Range(i + 1, 1, i + 1, 1),
      options: { isWholeLine: false, linesDecorationsClassName: isUncommitted(l) ? "annot-new" : `annot-${Math.round(ageShade(l.time, min, max) * 4)}` },
    }));
    if (decos.current) decos.current.set(ds); else decos.current = e.createDecorationsCollection(ds);
  };
  useEffect(paint, [lines, min, max]);

  if (err) return <div className="muted" style={{ flex: 1, display: "grid", placeItems: "center" }}>{err}</div>;
  if (text === null) return <div className="muted" style={{ padding: 16 }}>Loading…</div>;

  return (
    <div style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0 }}>
      <div className="muted ellipsis" style={{ height: 28, display: "flex", alignItems: "center", gap: 8, padding: "0 12px", borderBottom: "1px solid var(--border)", fontSize: 12, flexShrink: 0 }}>
        {hover ? (isUncommitted(hover) ? "Not committed yet" : <>
          <span className="mono" style={{ color: "var(--accent-hover)" }}>{hover.hash.slice(0, 8)}</span>
          <span>{blameLabel(hover)}</span>
          <span style={{ color: "var(--text)" }} className="ellipsis">{hover.summary}</span>
          <span>· click to show in Log</span>
        </>) : `Annotated with Git Blame — ${path}`}
      </div>
      <div style={{ flex: 1, minHeight: 0 }}>
        <Editor theme={editorTheme} language={languageForPath(path)} value={text}
          options={{
            readOnly: true, automaticLayout: true, minimap: { enabled: false }, scrollBeyondLastLine: false, stickyScroll: { enabled: false },
            fontFamily: "JetBrains Mono, SF Mono, Menlo, Consolas, monospace", fontSize: 13, lineHeight: 20,
            lineNumbersMinChars: LABEL_W,
            lineNumbers: (n) => {
              const l = lines[n - 1];
              if (!l) return String(n);
              const lbl = blameLabel(l);
              return (lbl.length > LABEL_W - 6 ? lbl.slice(0, LABEL_W - 7) + "…" : lbl).padEnd(LABEL_W - 5, " ") + String(n).padStart(4, " ");
            },
          }}
          onMount={(e) => {
            ed.current = e;
            paint();
            e.onMouseMove((ev) => {
              const t = ev.target;
              if (t.type === monaco.editor.MouseTargetType.GUTTER_LINE_NUMBERS || t.type === monaco.editor.MouseTargetType.GUTTER_LINE_DECORATIONS) {
                setHover(linesRef.current[(t.position?.lineNumber ?? 0) - 1] ?? null);
              } else setHover(null);
            });
            e.onMouseDown((ev) => {
              const t = ev.target;
              if (t.type !== monaco.editor.MouseTargetType.GUTTER_LINE_NUMBERS && t.type !== monaco.editor.MouseTargetType.GUTTER_LINE_DECORATIONS) return;
              const l = linesRef.current[(t.position?.lineNumber ?? 0) - 1];
              if (l && !isUncommitted(l)) useStore.getState().selectInLog(l.hash);
            });
          }} />
      </div>
    </div>
  );
}
