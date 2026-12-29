//! Partial (chunk / line) commits: commit selected changes of a file without touching the working tree.
//!
//! Hunks are computed against HEAD (the app shows working tree vs HEAD). A commit builds the new tree
//! in a temporary index (`GIT_INDEX_FILE`) seeded from HEAD, so neither the working tree nor other
//! files' staged state are touched. Afterwards the real index entries of the committed paths are
//! reset to the new HEAD.

use super::runner;
use super::status::status;
use super::types::ChangeKind;
use super::{commit::has_head, ops};
use crate::error::{GitError, GitResult};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

const NO_EOL: &str = "\\ No newline at end of file";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HunkLine {
    /// ' ' context, '+' added, '-' removed
    pub kind: char,
    /// line text without the leading marker and without the `\n` (a CRLF file keeps its `\r`)
    pub text: String,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    /// followed by "\ No newline at end of file": the last line of its side has no terminating newline
    pub no_eol: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hunk {
    pub index: usize,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub header: String,
    pub lines: Vec<HunkLine>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartialSelection {
    pub path: String,
    /// per hunk index, the indexes (within hunk.lines) of the +/- lines to include
    pub lines: Vec<(usize, Vec<usize>)>,
}

// ---------------------------------------------------------------- parsing

fn parse_range(s: &str) -> Option<(u32, u32)> {
    match s.split_once(',') {
        Some((a, b)) => Some((a.parse().ok()?, b.parse().ok()?)),
        None => Some((s.parse().ok()?, 1)),
    }
}

fn parse_header(line: &str) -> Option<(u32, u32, u32, u32)> {
    let rest = line.strip_prefix("@@ ")?;
    let ranges = &rest[..rest.find(" @@")?];
    let (old, new) = ranges.split_once(' ')?;
    let (os, ol) = parse_range(old.strip_prefix('-')?)?;
    let (ns, nl) = parse_range(new.strip_prefix('+')?)?;
    Some((os, ol, ns, nl))
}

/// Parse the hunks of a single-file unified diff (`git diff` output). Pure.
pub fn parse_hunks(diff: &str) -> Vec<Hunk> {
    let mut hunks: Vec<Hunk> = Vec::new();
    let (mut o, mut n, mut rem_old, mut rem_new) = (0u32, 0u32, 0u32, 0u32);
    for raw in diff.split('\n') {
        if raw.starts_with("@@ ")
            && let Some((os, ol, ns, nl)) = parse_header(raw)
        {
            hunks.push(Hunk {
                index: hunks.len(),
                old_start: os,
                old_lines: ol,
                new_start: ns,
                new_lines: nl,
                header: raw.trim_end_matches('\r').to_string(),
                lines: Vec::new(),
            });
            (o, n, rem_old, rem_new) = (os, ns, ol, nl);
            continue;
        }
        let Some(h) = hunks.last_mut() else { continue };
        if raw.starts_with('\\') {
            if let Some(last) = h.lines.last_mut() {
                last.no_eol = true;
            }
            continue;
        }
        if rem_old == 0 && rem_new == 0 {
            continue;
        }
        let (kind, text) = match raw.chars().next() {
            // an empty line is blank context (diff.suppressBlankEmpty)
            None => (' ', ""),
            Some(c @ (' ' | '+' | '-')) => (c, &raw[1..]),
            Some(_) => {
                (rem_old, rem_new) = (0, 0);
                continue;
            }
        };
        let (old_no, new_no) = match kind {
            ' ' => (Some(o), Some(n)),
            '-' => (Some(o), None),
            _ => (None, Some(n)),
        };
        if old_no.is_some() {
            o += 1;
            rem_old = rem_old.saturating_sub(1);
        }
        if new_no.is_some() {
            n += 1;
            rem_new = rem_new.saturating_sub(1);
        }
        h.lines.push(HunkLine { kind, text: text.to_string(), old_no, new_no, no_eol: false });
    }
    hunks
}

// ---------------------------------------------------------------- git helpers

/// Run git with literal pathspecs, optionally against another index file and with stdin data.
fn git(repo: &Path, index: Option<&Path>, args: &[&str], stdin: Option<&[u8]>) -> GitResult<Vec<u8>> {
    let mut c = runner::command(repo, args)?;
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(i) = index {
        c.env("GIT_INDEX_FILE", i);
    }
    if stdin.is_some() {
        c.stdin(Stdio::piped());
    }
    let mut child = c.spawn().map_err(|e| GitError::Io(format!("failed to start git: {e}")))?;
    let writer = match (stdin, child.stdin.take()) {
        (Some(data), Some(mut pipe)) => {
            let data = data.to_vec();
            Some(std::thread::spawn(move || {
                let _ = pipe.write_all(&data);
            }))
        }
        _ => None,
    };
    let out = child.wait_with_output()?;
    if let Some(w) = writer {
        let _ = w.join();
    }
    if !out.status.success() {
        return Err(GitError::Command {
            args: args.join(" "),
            code: out.status.code().unwrap_or(-1),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }
    Ok(out.stdout)
}

fn git_with_paths(repo: &Path, index: Option<&Path>, head: &[&str], paths: &[String]) -> GitResult<Vec<u8>> {
    let paths: Vec<String> = paths.iter().map(|p| runner::literal(p)).collect();
    let args: Vec<&str> = head.iter().copied().chain(["--"]).chain(paths.iter().map(String::as_str)).collect();
    git(repo, index, &args, None)
}

/// Hunks of `path`, working tree vs HEAD.
pub fn file_hunks(repo: &Path, path: &str) -> GitResult<Vec<Hunk>> {
    let out = git(repo, None, &["diff", "HEAD", "--no-color", "--no-ext-diff", "--no-textconv", "-U3", "--", &runner::literal(path)], None)?;
    let text = String::from_utf8(out).map_err(|_| GitError::Other(format!("{path} is not UTF-8 text; select changes is not supported for it")))?;
    Ok(parse_hunks(&text))
}

// ---------------------------------------------------------------- patch building

struct OutLine<'a> {
    kind: char,
    text: &'a str,
    no_eol: bool,
}

/// The lines of one hunk with only the selected changes, or None when nothing in it is selected.
fn select_hunk<'a>(h: &'a Hunk, sel: &HashSet<usize>) -> Option<Vec<OutLine<'a>>> {
    if !h.lines.iter().enumerate().any(|(i, l)| l.kind != ' ' && sel.contains(&i)) {
        return None;
    }
    let line = |i: usize, kind: char| OutLine { kind, text: &h.lines[i].text, no_eol: h.lines[i].no_eol };
    let mut out: Vec<OutLine> = Vec::new();
    let mut i = 0;
    while i < h.lines.len() {
        if h.lines[i].kind == ' ' {
            out.push(line(i, ' '));
            i += 1;
            continue;
        }
        // a run of changes: removed lines are paired with added lines by position, so an unselected
        // removal stays where it was relative to the selected additions
        let start = i;
        while i < h.lines.len() && h.lines[i].kind != ' ' {
            i += 1;
        }
        let olds: Vec<usize> = (start..i).filter(|&k| h.lines[k].kind == '-').collect();
        let news: Vec<usize> = (start..i).filter(|&k| h.lines[k].kind == '+' && sel.contains(&k)).collect();
        let news_pos: Vec<usize> = (start..i).filter(|&k| h.lines[k].kind == '+').enumerate().filter(|(_, k)| sel.contains(k)).map(|(p, _)| p).collect();
        let (mut oi, mut ni) = (0usize, 0usize);
        let flush = |oi: &mut usize, out: &mut Vec<OutLine<'a>>| {
            while *oi < olds.len() && sel.contains(&olds[*oi]) {
                out.push(line(olds[*oi], '-'));
                *oi += 1;
            }
        };
        flush(&mut oi, &mut out);
        loop {
            match (oi < olds.len(), ni < news.len()) {
                (false, false) => break,
                (true, true) if news_pos[ni] < oi => {
                    out.push(line(news[ni], '+'));
                    ni += 1;
                }
                (true, _) => {
                    out.push(line(olds[oi], ' '));
                    oi += 1;
                    flush(&mut oi, &mut out);
                }
                (false, true) => {
                    out.push(line(news[ni], '+'));
                    ni += 1;
                }
            }
        }
    }
    // A line without a trailing newline must stay the last one of its side. When selected lines now
    // follow it, it needs the newline: a kept line becomes "-x (no newline) / +x", an addition just gains it.
    let mut fixed: Vec<OutLine> = Vec::with_capacity(out.len() + 1);
    for k in 0..out.len() {
        let l = &out[k];
        let followed = out[k + 1..].iter().any(|o| o.kind != '-');
        if l.no_eol && l.kind != '-' && followed {
            if l.kind == ' ' {
                fixed.push(OutLine { kind: '-', text: l.text, no_eol: true });
            }
            fixed.push(OutLine { kind: '+', text: l.text, no_eol: false });
        } else {
            fixed.push(OutLine { kind: l.kind, text: l.text, no_eol: l.no_eol });
        }
    }
    Some(fixed)
}

/// C-style quoting as git does for unusual path names.
fn quote_path(prefix: &str, path: &str) -> String {
    let full = format!("{prefix}{path}");
    if !full.bytes().any(|b| !(0x20..0x7f).contains(&b) || b == b'"' || b == b'\\') {
        return full;
    }
    let mut s = String::from("\"");
    for b in full.bytes() {
        match b {
            b'"' => s.push_str("\\\""),
            b'\\' => s.push_str("\\\\"),
            b'\t' => s.push_str("\\t"),
            b'\n' => s.push_str("\\n"),
            0x20..=0x7e => s.push(b as char),
            _ => s.push_str(&format!("\\{b:03o}")),
        }
    }
    s.push('"');
    s
}

fn range(start: u32, count: u32) -> String {
    if count == 1 { start.to_string() } else { format!("{start},{count}") }
}

/// Patch (against HEAD) containing only the selected lines of `hunks`. Unselected additions are
/// dropped, unselected removals become context, hunk headers are recomputed and hunks without a
/// selected line are left out. Returns "" when nothing is selected. Pure.
pub fn build_patch(path: &str, hunks: &[Hunk], selection: &[(usize, Vec<usize>)]) -> String {
    let mut body = String::new();
    let mut delta: i64 = 0;
    for h in hunks {
        let sel: HashSet<usize> = selection.iter().filter(|(i, _)| *i == h.index).flat_map(|(_, v)| v.iter().copied()).collect();
        let Some(lines) = select_hunk(h, &sel) else { continue };
        let old_count = lines.iter().filter(|l| l.kind != '+').count() as i64;
        let new_count = lines.iter().filter(|l| l.kind != '-').count() as i64;
        let first_old = if h.old_lines == 0 { h.old_start as i64 + 1 } else { h.old_start as i64 };
        let first_new = first_old + delta;
        let new_start = if new_count == 0 { first_new - 1 } else { first_new };
        delta += new_count - old_count;
        body.push_str(&format!("@@ -{} +{} @@\n", range(h.old_start, old_count as u32), range(new_start.max(0) as u32, new_count as u32)));
        for l in &lines {
            body.push(l.kind);
            body.push_str(l.text);
            body.push('\n');
            if l.no_eol {
                body.push_str(NO_EOL);
                body.push('\n');
            }
        }
    }
    if body.is_empty() {
        return body;
    }
    let (a, b) = (quote_path("a/", path), quote_path("b/", path));
    format!("diff --git {a} {b}\n--- {a}\n+++ {b}\n{body}")
}

// ---------------------------------------------------------------- commit

/// Temporary index file next to the real one, removed on drop.
struct TempIndex(PathBuf);

impl TempIndex {
    fn new(repo: &Path) -> GitResult<(Self, PathBuf)> {
        let real = ops::git_path(repo, "index")?;
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let tmp = real.with_file_name(format!("index.git-tools-partial.{}.{nanos}", std::process::id()));
        Ok((TempIndex(tmp), real))
    }
}

impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let mut lock = self.0.clone().into_os_string();
        lock.push(".lock");
        let _ = std::fs::remove_file(PathBuf::from(lock));
    }
}

fn op_label(kind: ops::OpKind) -> &'static str {
    match kind {
        ops::OpKind::Merge => "merge",
        ops::OpKind::Rebase => "rebase",
        ops::OpKind::CherryPick => "cherry-pick",
        ops::OpKind::Revert => "revert",
    }
}

/// Commit `whole_paths` as they are in the working tree plus the selected lines of the `partial`
/// files (which must be tracked, modified files). The working tree is not modified; other files'
/// index state is kept. Returns the new HEAD hash.
pub fn commit_partial(repo: &Path, message: &str, amend: bool, whole_paths: &[String], partial: &[PartialSelection]) -> GitResult<String> {
    runner::require_trust(repo)?;
    if message.trim().is_empty() {
        return Err(GitError::Other("Commit message is empty".into()));
    }
    if !has_head(repo) {
        return Err(GitError::Other("Committing selected changes needs an existing commit".into()));
    }
    if let Some(op) = ops::operation_state(repo)? {
        return Err(GitError::Other(format!("Committing selected changes is not possible while a {} is in progress", op_label(op.kind))));
    }
    if ops::needs_index_commit(repo) {
        return Err(GitError::Other("Committing selected changes is not possible during a merge".into()));
    }

    let changes = status(repo)?;
    let mut patches: Vec<(String, String)> = Vec::new();
    let partial_paths: HashSet<&str> = partial.iter().map(|p| p.path.as_str()).collect();
    for p in partial {
        let Some(c) = changes.iter().find(|c| c.path == p.path) else {
            return Err(GitError::Other(format!("{} has no local changes", p.path)));
        };
        if c.kind != ChangeKind::Modified {
            return Err(GitError::Other(format!("Selecting changes is only supported for modified files: {}", p.path)));
        }
        let hunks = file_hunks(repo, &p.path)?;
        let patch = build_patch(&p.path, &hunks, &p.lines);
        if !patch.is_empty() {
            patches.push((p.path.clone(), patch));
        }
    }
    let wanted: HashSet<&str> = whole_paths.iter().map(|s| s.as_str()).collect();
    let mut pathspec: Vec<String> = Vec::new();
    for c in changes.iter().filter(|c| wanted.contains(c.path.as_str()) && !partial_paths.contains(c.path.as_str())) {
        pathspec.push(c.path.clone());
        if c.kind == ChangeKind::Renamed
            && let Some(o) = &c.orig_path
        {
            pathspec.push(o.clone());
        }
    }
    if pathspec.is_empty() && patches.is_empty() && !amend {
        return Err(GitError::Other("No changes selected to commit".into()));
    }

    let (tmp, real) = TempIndex::new(repo)?;
    let idx = Some(tmp.0.as_path());
    // Seed the temporary index with HEAD. Starting from a copy of the real index lets git reuse its
    // stat data (no rehashing of every file); fall back to a plain read when that is not possible.
    let seeded = real.is_file() && std::fs::copy(&real, &tmp.0).is_ok() && git(repo, idx, &["read-tree", "-m", "HEAD"], None).is_ok();
    if !seeded {
        let _ = std::fs::remove_file(&tmp.0);
        git(repo, idx, &["read-tree", "HEAD"], None)?;
    }
    if !pathspec.is_empty() {
        git_with_paths(repo, idx, &["add", "-A"], &pathspec)?;
    }
    for (path, patch) in &patches {
        git(repo, idx, &["apply", "--cached", "--recount", "--whitespace=nowarn", "-"], Some(patch.as_bytes()))
            .map_err(|e| GitError::Other(format!("Could not apply the selected changes of {path}: {e}")))?;
    }
    let mut args = vec!["commit", "-q", "-m", message];
    if amend {
        args.push("--amend");
    }
    git(repo, idx, &args, None)?;
    drop(tmp);

    // the real index entries of everything committed now match the new HEAD
    let mut committed = pathspec;
    committed.extend(patches.into_iter().map(|(p, _)| p));
    if !committed.is_empty() {
        git_with_paths(repo, None, &["reset", "-q"], &committed)?;
    }
    Ok(runner::run(repo, &["rev-parse", "HEAD"])?.trim().to_string())
}
