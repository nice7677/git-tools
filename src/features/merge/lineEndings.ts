/**
 * The editor has one line ending for the whole text and turns all others into it. So it gets `\n` only, and each line
 * gets its own ending back when the result is saved.
 */
export interface Line { text: string; eol: string }

/** Lines as the editor sees them: a `\r` alone ends one, too. The last has no ending, and may be empty. */
export function splitLines(s: string): Line[] {
  const out: Line[] = [];
  let from = 0;
  for (const m of s.matchAll(/\r\n|\n|\r/g)) {
    out.push({ text: s.slice(from, m.index), eol: m[0] });
    from = m.index + m[0].length;
  }
  out.push({ text: s.slice(from), eol: "" });
  return out;
}

export const forEditor = (s: string) => s.replace(/\r\n|\r/g, "\n");

/**
 * For each line of `b` the line of `a` it was, or -1: a shortest edit script (Myers). Where the texts differ too much to
 * find one quickly, what is between their common beginning and end counts as new.
 */
export function matchLines(a: string[], b: string[], maxEdits = 2000): Int32Array {
  const match = new Int32Array(b.length).fill(-1);
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) { match[start] = start; start++; }
  let endA = a.length, endB = b.length;
  while (endA > start && endB > start && a[endA - 1] === b[endB - 1]) match[--endB] = --endA;
  const n = endA - start, m = endB - start;
  if (!n || !m) return match;

  const max = Math.min(n + m, maxEdits);
  const far = new Int32Array(2 * max + 3);
  const at = max + 1;
  const trace: Int32Array[] = [];
  for (let d = 0; d <= max; d++) {
    trace.push(far.slice(at - d - 1, at + d + 2));
    for (let k = -d; k <= d; k += 2) {
      let x = k === -d || (k !== d && far[at + k - 1] < far[at + k + 1]) ? far[at + k + 1] : far[at + k - 1] + 1;
      while (x < n && x - k < m && a[start + x] === b[start + x - k]) x++;
      far[at + k] = x;
      if (x < n || x - k < m) continue;
      // back along the way that led here
      let px = n, py = m;
      for (let e = d; e >= 0; e--) {
        const v = trace[e], mid = e + 1, kk = px - py;
        const down = kk === -e || (kk !== e && v[mid + kk - 1] < v[mid + kk + 1]);
        const fromX = e === 0 ? 0 : down ? v[mid + kk + 1] : v[mid + kk - 1];
        const fromY = e === 0 ? 0 : fromX - (down ? kk + 1 : kk - 1);
        while (px > fromX && py > fromY && a[start + px - 1] === b[start + py - 1]) match[start + --py] = start + --px;
        px = fromX; py = fromY;
      }
      return match;
    }
  }
  return match;
}

/**
 * The editor's text with the line endings of `source`, the text it would be without changes by hand. A line written by
 * hand gets the ending it has in one of `others`, else that of the line before it.
 */
export function restoreEndings(edited: string, source: string, others: string[] = []): string {
  if (edited === forEditor(source)) return source;
  const from = splitLines(source);
  const to = splitLines(edited);
  const match = matchLines(from.map((l) => l.text), to.map((l) => l.text));
  const known = new Map<string, string>();
  for (const l of others.flatMap(splitLines)) if (l.eol && !known.has(l.text)) known.set(l.text, l.eol);
  const count = (eol: string) => from.filter((l) => l.eol === eol).length;
  const usual = count("\r\n") > count("\n") ? "\r\n" : "\n";
  // for a line written at the beginning
  let before = from[0].eol === "\r" ? "" : from[0].eol;
  return to.map((l, i) => {
    if (i === to.length - 1) return l.text;
    let eol = match[i] >= 0 ? from[match[i]].eol : known.get(l.text) ?? "";
    if (!eol) eol = before === "\r\n" || before === "\n" ? before : usual;
    // or the two would become one ending
    if (before === "\r" && !l.text && eol === "\n") eol = "\r\n";
    before = eol;
    return l.text + eol;
  }).join("");
}
