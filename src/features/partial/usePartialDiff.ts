import { useEffect, useMemo, useRef, useState } from "react";
import type { editor } from "monaco-editor";
import { partialApi, type Hunk } from "../../api/partial";
import type { DiffRequest } from "../../api/types";
import { useStore } from "../../store";
import { monaco } from "../diff/monacoSetup";
import { blockState, changeBlocks, hunksSignature, initialSelection, isSelected, selectionState, toggleLines, type Block } from "./selection";
import { usePartial } from "./store";
import "./partial.css";

type LineRef = [hunk: number, line: number];

/**
 * Change-block and line checkboxes in a working-tree diff (HEAD vs working tree of a modified file).
 * Block checkboxes sit in the modified editor's glyph margin; single lines toggle by clicking their
 * line-decoration area (added lines in the modified editor, removed lines in the original one).
 */
export function usePartialDiff(req: DiffRequest, reloadKey: unknown, contentKey: unknown) {
  const repo = useStore((s) => s.repo)!;
  const changes = useStore((s) => s.changes);
  const op = useStore((s) => s.op);
  const kind = useMemo(() => changes.find((c) => c.path === req.path)?.kind, [changes, req.path]);
  const enabled = req.leftRev === "HEAD" && req.rightRev === null && !req.annotate && !req.kind && kind === "Modified" && !op;

  const fileChecked = usePartial((s) => s.checked.has(req.path));
  const stored = usePartial((s) => s.selections[req.path]);
  const storedSig = usePartial((s) => s.sigs[req.path]);

  const [hunks, setHunks] = useState<Hunk[] | null>(null);
  const [ed, setEd] = useState<editor.IStandaloneDiffEditor | null>(null);
  const decos = useRef<{ mod?: editor.IEditorDecorationsCollection; orig?: editor.IEditorDecorationsCollection }>({});

  useEffect(() => {
    if (!enabled) { setHunks(null); return; }
    let alive = true;
    partialApi.fileHunks(repo, req.path).then((h) => { if (alive) setHunks(h); }).catch(() => { if (alive) setHunks(null); });
    return () => { alive = false; };
  }, [enabled, repo, req.path, reloadKey]);

  // a selection made on a different diff (file edited since) cannot be applied any more
  useEffect(() => {
    if (!hunks || !stored || storedSig === hunksSignature(hunks)) return;
    usePartial.getState().setChecked([req.path], false);
    useStore.getState().notify("warning", "File changed since its changes were selected", `${req.path}: select the changes to commit again.`);
  }, [hunks, stored, storedSig, req.path]);

  const active = enabled && !!hunks && hunks.length > 0;
  const sel = useMemo(() => (hunks ? stored ?? initialSelection(hunks, fileChecked) : {}), [hunks, stored, fileChecked]);
  const blocks = useMemo(() => (hunks ? changeBlocks(hunks) : []), [hunks]);
  const maps = useMemo(() => {
    const byAnchor = new Map<number, Block>();
    for (const b of blocks) if (!byAnchor.has(b.anchor)) byAnchor.set(b.anchor, b);
    const added = new Map<number, LineRef>();
    const removed = new Map<number, LineRef>();
    for (const h of hunks ?? []) {
      h.lines.forEach((l, i) => {
        if (l.kind === "+" && l.newNo !== null) added.set(l.newNo, [h.index, i]);
        if (l.kind === "-" && l.oldNo !== null) removed.set(l.oldNo, [h.index, i]);
      });
    }
    return { byAnchor, added, removed };
  }, [blocks, hunks]);

  // latest state for the mouse handlers registered once per editor
  const live = useRef({ active, hunks, sel, maps, path: req.path });
  live.current = { active, hunks, sel, maps, path: req.path };

  const toggle = (hunk: number, lines: number[]) => {
    const { hunks: h, sel: s, path } = live.current;
    if (h) usePartial.getState().setSelection(path, h, toggleLines(s, hunk, lines));
  };

  const attach = (e: editor.IStandaloneDiffEditor) => {
    decos.current = {};
    const T = monaco.editor.MouseTargetType;
    e.getModifiedEditor().onMouseDown((ev) => {
      const line = ev.target.position?.lineNumber;
      if (!live.current.active || !line) return;
      if (ev.target.type === T.GUTTER_GLYPH_MARGIN) {
        const b = live.current.maps.byAnchor.get(line);
        if (b) toggle(b.hunk, b.lines);
      } else if (ev.target.type === T.GUTTER_LINE_DECORATIONS) {
        const r = live.current.maps.added.get(line);
        if (r) toggle(r[0], [r[1]]);
      }
    });
    e.getOriginalEditor().onMouseDown((ev) => {
      const line = ev.target.position?.lineNumber;
      if (!live.current.active || !line || ev.target.type !== T.GUTTER_LINE_DECORATIONS) return;
      const r = live.current.maps.removed.get(line);
      if (r) toggle(r[0], [r[1]]);
    });
    setEd(e);
  };

  useEffect(() => {
    if (!ed) return;
    const mod = ed.getModifiedEditor(), orig = ed.getOriginalEditor();
    const modDecos: editor.IModelDeltaDecoration[] = [];
    const origDecos: editor.IModelDeltaDecoration[] = [];
    const lineDeco = (target: editor.ICodeEditor, line: number, on: boolean, out: editor.IModelDeltaDecoration[]) => {
      const model = target.getModel();
      if (!model || line < 1 || line > model.getLineCount()) return;
      out.push({
        range: new monaco.Range(line, 1, line, model.getLineMaxColumn(line)),
        options: {
          isWholeLine: true,
          linesDecorationsClassName: `partial-line partial-line-${on ? "on" : "off"}`,
          className: on ? undefined : "partial-excluded-line",
          inlineClassName: on ? undefined : "partial-excluded-text",
        },
      });
    };
    if (active && hunks) {
      const modLines = mod.getModel()?.getLineCount() ?? 0;
      for (const [anchor, b] of maps.byAnchor) {
        if (anchor > modLines) continue;
        modDecos.push({
          range: new monaco.Range(anchor, 1, anchor, 1),
          options: { glyphMarginClassName: `partial-cb partial-cb-${blockState(sel, b)}`, glyphMarginHoverMessage: { value: "Include in commit" } },
        });
      }
      for (const [line, [h, i]] of maps.added) lineDeco(mod, line, isSelected(sel, h, i), modDecos);
      for (const [line, [h, i]] of maps.removed) lineDeco(orig, line, isSelected(sel, h, i), origDecos);
    }
    if (decos.current.mod) decos.current.mod.set(modDecos); else decos.current.mod = mod.createDecorationsCollection(modDecos);
    if (decos.current.orig) decos.current.orig.set(origDecos); else decos.current.orig = orig.createDecorationsCollection(origDecos);
  }, [ed, active, hunks, sel, maps, contentKey]);

  const state = active && hunks ? selectionState(hunks, sel) : null;
  /** Monaco options for the diff editor while selection is active */
  const options: editor.IDiffEditorOptions = active
    ? { glyphMargin: true, lineDecorationsWidth: 14, renderIndicators: false, renderMarginRevertIcon: false, renderGutterMenu: false }
    : { glyphMargin: false, lineDecorationsWidth: 10, renderIndicators: true };
  return { active, state, attach, options };
}
