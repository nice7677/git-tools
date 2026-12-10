import * as monaco from "monaco-editor";
import { loader } from "@monaco-editor/react";
import EditorWorker from "monaco-editor/editor/editor.worker?worker";

// Bundle Monaco locally (no CDN) — the app must work offline.
(self as unknown as { MonacoEnvironment: monaco.Environment }).MonacoEnvironment = {
  getWorker: () => new EditorWorker(),
};
loader.config({ monaco });

// This is a Git tool, not an IDE: turn off language services (they need workers we don't bundle
// and would flag "errors" in files shown without project context). Syntax highlighting stays.
{
  const m = monaco as unknown as Record<string, Record<string, { setModeConfiguration?: (c: object) => void } | undefined> | undefined>;
  const defaults = [
    m.typescript?.typescriptDefaults, m.typescript?.javascriptDefaults,
    m.json?.jsonDefaults, m.css?.cssDefaults, m.css?.scssDefaults, m.css?.lessDefaults,
    m.html?.htmlDefaults, m.html?.handlebarDefaults, m.html?.razorDefaults,
  ];
  for (const d of defaults) d?.setModeConfiguration?.({});
}

monaco.editor.defineTheme("intellij-dark", {
  base: "vs-dark",
  inherit: true,
  rules: [
    { token: "comment", foreground: "7A7E85", fontStyle: "italic" },
    { token: "keyword", foreground: "CF8E6D" },
    { token: "string", foreground: "6AAB73" },
    { token: "number", foreground: "2AACB8" },
    { token: "type", foreground: "BCBEC4" },
    { token: "tag", foreground: "D5B778" },
    { token: "attribute.name", foreground: "BABABA" },
  ],
  colors: {
    "editor.background": "#1E1F22",
    "editor.foreground": "#BCBEC4",
    "editorLineNumber.foreground": "#4B5059",
    "editorLineNumber.activeForeground": "#A1A3AB",
    "editor.lineHighlightBackground": "#26282E",
    "editor.selectionBackground": "#214283",
    "editorGutter.background": "#1E1F22",
    "diffEditor.insertedLineBackground": "#2944366E",
    "diffEditor.insertedTextBackground": "#3F6E4F80",
    "diffEditor.removedLineBackground": "#484A4A80",
    "diffEditor.removedTextBackground": "#6A6D7080",
    "diffEditor.border": "#393B40",
    "diffEditor.diagonalFill": "#393B4080",
    "scrollbarSlider.background": "#4E515766",
    "scrollbarSlider.hoverBackground": "#5A5D6399",
    "editorOverviewRuler.border": "#00000000",
  },
});

monaco.editor.defineTheme("intellij-light", {
  base: "vs",
  inherit: true,
  rules: [
    { token: "comment", foreground: "8C8C8C", fontStyle: "italic" },
    { token: "keyword", foreground: "0033B3" },
    { token: "string", foreground: "067D17" },
    { token: "number", foreground: "1750EB" },
    { token: "type", foreground: "000000" },
    { token: "tag", foreground: "0033B3" },
    { token: "attribute.name", foreground: "174AD4" },
  ],
  colors: {
    "editor.background": "#FFFFFF",
    "editor.foreground": "#080808",
    "editorLineNumber.foreground": "#AEB3C2",
    "editorLineNumber.activeForeground": "#767A8A",
    "editor.lineHighlightBackground": "#F5F8FE",
    "editor.selectionBackground": "#A6D2FF",
    "editorGutter.background": "#FFFFFF",
    "diffEditor.insertedLineBackground": "#C9F0D180",
    "diffEditor.insertedTextBackground": "#9BE0AA80",
    "diffEditor.removedLineBackground": "#E3E5EA99",
    "diffEditor.removedTextBackground": "#C9CCD6AA",
    "diffEditor.border": "#EBECF0",
    "diffEditor.diagonalFill": "#EBECF0",
    "scrollbarSlider.background": "#C9CCD680",
    "scrollbarSlider.hoverBackground": "#AEB3C2AA",
    "editorOverviewRuler.border": "#00000000",
  },
});

export function languageForPath(path: string): string {
  const name = path.slice(path.lastIndexOf("/") + 1).toLowerCase();
  const ext = name.includes(".") ? name.slice(name.lastIndexOf(".")) : "";
  for (const l of monaco.languages.getLanguages()) {
    if (l.filenames?.some((f) => f.toLowerCase() === name)) return l.id;
    if (ext && l.extensions?.includes(ext)) return l.id;
  }
  return "plaintext";
}

export { monaco };
