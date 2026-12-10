mod common;
use common::TestRepo;
use git_tools_lib::git::partial::*;

fn files_in_head(r: &TestRepo) -> Vec<String> {
    let mut v: Vec<String> = r.git(&["-c", "core.quotepath=false", "show", "--no-renames", "--name-only", "--format=", "HEAD"]).lines().map(String::from).collect();
    v.sort();
    v
}
fn head_content(r: &TestRepo, path: &str) -> String {
    r.git(&["show", &format!("HEAD:{path}")])
}
fn index_content(r: &TestRepo, path: &str) -> String {
    r.git(&["show", &format!(":{path}")])
}
fn numbered(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("line {i}")).collect()
}
fn join(lines: &[String]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}
fn sel(path: &str, lines: Vec<(usize, Vec<usize>)>) -> PartialSelection {
    PartialSelection { path: path.into(), lines }
}
/// indexes of all +/- lines of a hunk
fn changed(h: &Hunk) -> Vec<usize> {
    h.lines.iter().enumerate().filter(|(_, l)| l.kind != ' ').map(|(i, _)| i).collect()
}

/// 20 lines, line 2 and line 18 changed in the working tree.
fn two_blocks(r: &TestRepo, path: &str) -> (String, String) {
    let old = numbered(20);
    r.write(path, &join(&old));
    r.commit_all("init");
    let mut new = old.clone();
    new[1] = "CHANGED 2".into();
    new[17] = "CHANGED 18".into();
    r.write(path, &join(&new));
    let mut first_only = old.clone();
    first_only[1] = "CHANGED 2".into();
    (join(&first_only), join(&new))
}

// ---------------------------------------------------------------- file_hunks

#[test]
fn file_hunks_two_separate_blocks() {
    let r = TestRepo::new();
    two_blocks(&r, "a.txt");
    let hunks = file_hunks(r.path(), "a.txt").unwrap();
    assert_eq!(hunks.len(), 2);
    let h = &hunks[0];
    assert_eq!(h.index, 0);
    assert_eq!((h.old_start, h.old_lines, h.new_start, h.new_lines), (1, 5, 1, 5));
    assert!(h.header.starts_with("@@ -1,5 +1,5 @@"), "{}", h.header);
    let kinds: String = h.lines.iter().map(|l| l.kind).collect();
    assert_eq!(kinds, " -+   ");
    assert_eq!(h.lines[1].text, "line 2");
    assert_eq!((h.lines[1].old_no, h.lines[1].new_no), (Some(2), None));
    assert_eq!(h.lines[2].text, "CHANGED 2");
    assert_eq!((h.lines[2].old_no, h.lines[2].new_no), (None, Some(2)));
    assert_eq!((h.lines[0].old_no, h.lines[0].new_no), (Some(1), Some(1)));
    assert_eq!(hunks[1].index, 1);
    assert_eq!((hunks[1].old_start, hunks[1].new_start), (15, 15));
}

#[test]
fn file_hunks_clean_file_is_empty() {
    let r = TestRepo::new();
    r.write("a.txt", "a\n");
    r.commit_all("init");
    assert!(file_hunks(r.path(), "a.txt").unwrap().is_empty());
}

// ---------------------------------------------------------------- commit_partial

#[test]
fn commit_only_first_hunk() {
    let r = TestRepo::new();
    let (first_only, both) = two_blocks(&r, "a.txt");
    let hunks = file_hunks(r.path(), "a.txt").unwrap();
    let h = commit_partial(r.path(), "first", false, &[], &[sel("a.txt", vec![(0, changed(&hunks[0]))])]).unwrap();
    assert_eq!(h, r.git(&["rev-parse", "HEAD"]).trim());
    assert_eq!(head_content(&r, "a.txt"), first_only);
    // working tree untouched, second change remains local
    assert_eq!(r.read("a.txt"), both);
    let rest = file_hunks(r.path(), "a.txt").unwrap();
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].old_start, 15);
    // real index matches the new HEAD for the committed path
    assert_eq!(index_content(&r, "a.txt"), first_only);
    assert_eq!(r.git(&["log", "-1", "--format=%s"]).trim(), "first");
    // the temporary index is gone
    let leftovers: Vec<_> = std::fs::read_dir(r.path().join(".git")).unwrap().filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().starts_with("index.")).collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn stale_selection_that_does_not_apply_is_an_error_and_cleans_up() {
    let r = TestRepo::new();
    two_blocks(&r, "a.txt");
    // a selection pointing at context only selects nothing -> nothing to commit
    assert!(commit_partial(r.path(), "x", false, &[], &[sel("a.txt", vec![(0, vec![0])])]).is_err());
    let leftovers: Vec<_> = std::fs::read_dir(r.path().join(".git")).unwrap().filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().starts_with("index.")).collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn commit_only_second_hunk() {
    let r = TestRepo::new();
    two_blocks(&r, "a.txt");
    let hunks = file_hunks(r.path(), "a.txt").unwrap();
    commit_partial(r.path(), "second", false, &[], &[sel("a.txt", vec![(1, changed(&hunks[1]))])]).unwrap();
    let mut expect = numbered(20);
    expect[17] = "CHANGED 18".into();
    assert_eq!(head_content(&r, "a.txt"), join(&expect));
}

#[test]
fn commit_some_lines_of_one_hunk() {
    let r = TestRepo::new();
    r.write("f.txt", "a\nb\nc\nd\n");
    r.commit_all("init");
    r.write("f.txt", "a\nB\nC\nd\n");
    let hunks = file_hunks(r.path(), "f.txt").unwrap();
    assert_eq!(hunks.len(), 1);
    let kinds: String = hunks[0].lines.iter().map(|l| l.kind).collect();
    assert_eq!(kinds, " --++ ");
    // delete "b" but keep "c"; add "C" but not "B"
    commit_partial(r.path(), "some", false, &[], &[sel("f.txt", vec![(0, vec![1, 4])])]).unwrap();
    assert_eq!(head_content(&r, "f.txt"), "a\nc\nC\nd\n");
    assert_eq!(r.read("f.txt"), "a\nB\nC\nd\n");
}

#[test]
fn mix_whole_and_partial_files() {
    let r = TestRepo::new();
    r.write("b.txt", "b\n");
    r.write("gone.txt", "g\n");
    two_blocks(&r, "a.txt");
    r.write("b.txt", "b2\n");
    std::fs::remove_file(r.path().join("gone.txt")).unwrap();
    r.write("new.txt", "n\n");
    r.write("skip.txt", "untracked, not selected\n");
    let hunks = file_hunks(r.path(), "a.txt").unwrap();
    let whole = vec!["b.txt".to_string(), "gone.txt".to_string(), "new.txt".to_string()];
    commit_partial(r.path(), "mix", false, &whole, &[sel("a.txt", vec![(1, changed(&hunks[1]))])]).unwrap();
    assert_eq!(files_in_head(&r), vec!["a.txt", "b.txt", "gone.txt", "new.txt"]);
    assert_eq!(head_content(&r, "b.txt"), "b2\n");
    assert_eq!(head_content(&r, "new.txt"), "n\n");
    let st = r.git(&["status", "--porcelain"]);
    assert_eq!(st, " M a.txt\n?? skip.txt\n");
}

#[test]
fn whole_renamed_file_includes_its_origin() {
    let r = TestRepo::new();
    r.write("old.txt", "same content here\nmore\n");
    two_blocks(&r, "a.txt");
    r.git(&["mv", "old.txt", "renamed.txt"]);
    let hunks = file_hunks(r.path(), "a.txt").unwrap();
    commit_partial(r.path(), "mv", false, &["renamed.txt".into()], &[sel("a.txt", vec![(0, changed(&hunks[0]))])]).unwrap();
    assert_eq!(files_in_head(&r), vec!["a.txt", "old.txt", "renamed.txt"]);
    assert_eq!(r.git(&["status", "--porcelain"]), " M a.txt\n");
}

#[test]
fn amend_with_partial() {
    let r = TestRepo::new();
    let (first_only, _) = two_blocks(&r, "a.txt");
    let parent = r.git(&["rev-parse", "HEAD"]);
    r.write("x.txt", "x\n");
    r.git(&["add", "x.txt"]);
    r.git(&["commit", "-q", "-m", "to amend"]);
    let hunks = file_hunks(r.path(), "a.txt").unwrap();
    commit_partial(r.path(), "amended", true, &[], &[sel("a.txt", vec![(0, changed(&hunks[0]))])]).unwrap();
    assert_eq!(r.git(&["rev-parse", "HEAD~1"]), parent);
    assert_eq!(r.git(&["log", "-1", "--format=%s"]).trim(), "amended");
    assert_eq!(files_in_head(&r), vec!["a.txt", "x.txt"]);
    assert_eq!(head_content(&r, "a.txt"), first_only);
}

#[test]
fn korean_path_with_spaces() {
    let r = TestRepo::new();
    let p = "폴더 이름/한글 파일.txt";
    let (first_only, both) = two_blocks(&r, p);
    let hunks = file_hunks(r.path(), p).unwrap();
    assert_eq!(hunks.len(), 2);
    commit_partial(r.path(), "한글", false, &[], &[sel(p, vec![(0, changed(&hunks[0]))])]).unwrap();
    assert_eq!(head_content(&r, p), first_only);
    assert_eq!(r.read(p), both);
}

#[test]
fn other_files_staged_state_untouched() {
    let r = TestRepo::new();
    r.write("c.txt", "c\n");
    two_blocks(&r, "a.txt");
    r.write("c.txt", "c staged\n");
    r.git(&["add", "c.txt"]);
    r.write("c.txt", "c staged\nand unstaged\n");
    let hunks = file_hunks(r.path(), "a.txt").unwrap();
    commit_partial(r.path(), "a only", false, &[], &[sel("a.txt", vec![(0, changed(&hunks[0]))])]).unwrap();
    assert_eq!(files_in_head(&r), vec!["a.txt"]);
    assert_eq!(r.git(&["diff", "--cached", "--name-only"]).trim(), "c.txt");
    assert_eq!(index_content(&r, "c.txt"), "c staged\n");
    assert_eq!(r.read("c.txt"), "c staged\nand unstaged\n");
}

#[test]
fn refuses_during_merge() {
    let r = TestRepo::new();
    r.write("f.txt", "base\n");
    r.write("a.txt", "1\n2\n3\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    r.write("f.txt", "feat\n");
    r.commit_all("feat");
    r.git(&["checkout", "-q", "main"]);
    r.write("f.txt", "main\n");
    r.commit_all("main");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    r.write("a.txt", "1\nX\n3\n");
    let hunks = file_hunks(r.path(), "a.txt").unwrap();
    let before = r.git(&["rev-parse", "HEAD"]);
    let err = commit_partial(r.path(), "nope", false, &[], &[sel("a.txt", vec![(0, changed(&hunks[0]))])]).unwrap_err();
    assert!(err.to_string().to_lowercase().contains("merge"), "{err}");
    assert_eq!(r.git(&["rev-parse", "HEAD"]), before);
}

#[test]
fn refuses_without_head() {
    let r = TestRepo::new();
    r.write("a.txt", "a\n");
    assert!(commit_partial(r.path(), "x", false, &[], &[sel("a.txt", vec![(0, vec![0])])]).is_err());
}

#[test]
fn refuses_empty_message() {
    let r = TestRepo::new();
    two_blocks(&r, "a.txt");
    assert!(commit_partial(r.path(), "  ", false, &[], &[sel("a.txt", vec![(0, vec![1, 2])])]).is_err());
}

#[test]
fn file_without_trailing_newline() {
    let r = TestRepo::new();
    r.write("n.txt", "a\nb\nc");
    r.commit_all("init");
    r.write("n.txt", "a\nB\nc\nd");
    let hunks = file_hunks(r.path(), "n.txt").unwrap();
    assert_eq!(hunks.len(), 1);
    let h = &hunks[0];
    let kinds: String = h.lines.iter().map(|l| l.kind).collect();
    assert_eq!(kinds, " --+++");
    assert!(h.lines[2].no_eol, "old last line has no newline");
    assert!(h.lines[5].no_eol, "new last line has no newline");
    assert_eq!(h.lines[5].text, "d");
    // only b -> B: the file keeps its missing trailing newline
    commit_partial(r.path(), "B", false, &[], &[sel("n.txt", vec![(0, vec![1, 3])])]).unwrap();
    assert_eq!(head_content(&r, "n.txt"), "a\nB\nc");
    assert_eq!(r.read("n.txt"), "a\nB\nc\nd");
    // now only add "d": "c" gains the newline it needs
    let hunks = file_hunks(r.path(), "n.txt").unwrap();
    let d = hunks[0].lines.iter().position(|l| l.kind == '+' && l.text == "d").unwrap();
    commit_partial(r.path(), "d", false, &[], &[sel("n.txt", vec![(0, vec![d])])]).unwrap();
    assert_eq!(head_content(&r, "n.txt"), "a\nB\nc\nd");
}

#[test]
fn crlf_file_keeps_line_endings() {
    let r = TestRepo::new();
    r.git(&["config", "core.autocrlf", "false"]);
    let old: String = (1..=20).map(|i| format!("l{i}\r\n")).collect();
    r.write("w.txt", &old);
    r.commit_all("init");
    let new = old.replace("l2\r\n", "L2\r\n").replace("l18\r\n", "L18\r\n");
    r.write("w.txt", &new);
    let hunks = file_hunks(r.path(), "w.txt").unwrap();
    assert_eq!(hunks.len(), 2);
    commit_partial(r.path(), "crlf", false, &[], &[sel("w.txt", vec![(0, changed(&hunks[0]))])]).unwrap();
    assert_eq!(head_content(&r, "w.txt"), old.replace("l2\r\n", "L2\r\n"));
    assert_eq!(r.read("w.txt"), new);
}

#[test]
fn refuses_partial_for_non_modified_file() {
    let r = TestRepo::new();
    r.write("a.txt", "a\n");
    r.commit_all("init");
    r.write("new.txt", "n\n");
    assert!(commit_partial(r.path(), "x", false, &[], &[sel("new.txt", vec![(0, vec![0])])]).is_err());
}

// ---------------------------------------------------------------- build_patch (pure)

const TWO_HUNKS: &str = "\
diff --git a/a.txt b/a.txt
index 1111111..2222222 100644
--- a/a.txt
+++ b/a.txt
@@ -1,5 +1,6 @@
 one
-two
+TWO
+two and a half
 three
 four
 five
@@ -15,5 +16,4 @@ fn ctx()
 fifteen
 sixteen
-seventeen
 eighteen
 nineteen
";

fn body(patch: &str) -> String {
    patch.split_once("+++ b/").map(|(_, rest)| rest.split_once('\n').unwrap().1.to_string()).unwrap()
}

#[test]
fn parse_hunks_reads_headers_and_numbers() {
    let h = parse_hunks(TWO_HUNKS);
    assert_eq!(h.len(), 2);
    assert_eq!((h[0].old_start, h[0].old_lines, h[0].new_start, h[0].new_lines), (1, 5, 1, 6));
    assert_eq!((h[1].old_start, h[1].old_lines, h[1].new_start, h[1].new_lines), (15, 5, 16, 4));
    assert_eq!(h[1].header, "@@ -15,5 +16,4 @@ fn ctx()");
    assert_eq!(h[0].lines[3].text, "two and a half");
    assert_eq!((h[0].lines[3].old_no, h[0].lines[3].new_no), (None, Some(3)));
    assert_eq!((h[0].lines[4].old_no, h[0].lines[4].new_no), (Some(3), Some(4)));
    assert_eq!((h[1].lines[2].old_no, h[1].lines[2].new_no), (Some(17), None));
    assert_eq!((h[1].lines[3].old_no, h[1].lines[3].new_no), (Some(18), Some(18)));
}

#[test]
fn parse_hunks_handles_blank_context_and_single_line_headers() {
    let d = "@@ -1 +1,2 @@\n a\n+b\n@@ -9,0 +11 @@\n+z\n";
    let h = parse_hunks(d);
    assert_eq!((h[0].old_start, h[0].old_lines, h[0].new_start, h[0].new_lines), (1, 1, 1, 2));
    assert_eq!((h[1].old_start, h[1].old_lines, h[1].new_start, h[1].new_lines), (9, 0, 11, 1));
    // diff.suppressBlankEmpty prints an empty line for blank context
    let h = parse_hunks("@@ -1,3 +1,3 @@\n a\n\n-c\n+C\n");
    assert_eq!(h[0].lines.len(), 4);
    assert_eq!(h[0].lines[1].kind, ' ');
    assert_eq!(h[0].lines[1].text, "");
}

#[test]
fn build_patch_everything_selected_reproduces_hunks() {
    let h = parse_hunks(TWO_HUNKS);
    let p = build_patch("a.txt", &h, &[(0, vec![1, 2, 3]), (1, vec![2])]);
    assert!(p.starts_with("diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n"), "{p}");
    assert_eq!(
        body(&p),
        "@@ -1,5 +1,6 @@\n one\n-two\n+TWO\n+two and a half\n three\n four\n five\n@@ -15,5 +16,4 @@\n fifteen\n sixteen\n-seventeen\n eighteen\n nineteen\n"
    );
}

#[test]
fn build_patch_nothing_selected_is_empty() {
    let h = parse_hunks(TWO_HUNKS);
    assert_eq!(build_patch("a.txt", &h, &[]), "");
    assert_eq!(build_patch("a.txt", &h, &[(0, vec![]), (1, vec![0])]), "", "context lines cannot be selected");
}

#[test]
fn build_patch_second_hunk_only_shifts_new_start() {
    let h = parse_hunks(TWO_HUNKS);
    let p = build_patch("a.txt", &h, &[(1, vec![2])]);
    assert_eq!(body(&p), "@@ -15,5 +15,4 @@\n fifteen\n sixteen\n-seventeen\n eighteen\n nineteen\n");
}

#[test]
fn build_patch_partial_lines_recount_headers() {
    let h = parse_hunks(TWO_HUNKS);
    // keep "two" (unselected '-' becomes context), add only "two and a half"
    let p = build_patch("a.txt", &h, &[(0, vec![3]), (1, vec![2])]);
    assert_eq!(
        body(&p),
        "@@ -1,5 +1,6 @@\n one\n two\n+two and a half\n three\n four\n five\n@@ -15,5 +16,4 @@\n fifteen\n sixteen\n-seventeen\n eighteen\n nineteen\n"
    );
    // only the deletion of "two"
    let p = build_patch("a.txt", &h, &[(0, vec![1])]);
    assert_eq!(body(&p), "@@ -1,5 +1,4 @@\n one\n-two\n three\n four\n five\n");
}

#[test]
fn build_patch_pure_addition_hunk() {
    let h = parse_hunks("@@ -3,0 +4,2 @@\n+x\n+y\n@@ -10,2 +12,2 @@\n-a\n+A\n b\n");
    let p = build_patch("f", &h, &[(0, vec![1]), (1, vec![0, 1])]);
    assert_eq!(body(&p), "@@ -3,0 +4 @@\n+y\n@@ -10,2 +11,2 @@\n-a\n+A\n b\n");
    let p = build_patch("f", &h, &[(1, vec![0])]);
    assert_eq!(body(&p), "@@ -10,2 +10 @@\n-a\n b\n");
}

#[test]
fn build_patch_keeps_crlf() {
    let h = parse_hunks("@@ -1,2 +1,2 @@\n a\r\n-b\r\n+B\r\n");
    assert_eq!(h[0].lines[1].text, "b\r");
    let p = build_patch("w.txt", &h, &[(0, vec![1, 2])]);
    assert_eq!(body(&p), "@@ -1,2 +1,2 @@\n a\r\n-b\r\n+B\r\n");
}

#[test]
fn build_patch_no_newline_markers() {
    let d = "@@ -1,3 +1,4 @@\n a\n-b\n-c\n\\ No newline at end of file\n+B\n+c\n+d\n\\ No newline at end of file\n";
    let h = parse_hunks(d);
    assert_eq!(h[0].lines.len(), 6);
    assert!(h[0].lines[2].no_eol && h[0].lines[5].no_eol);
    // everything
    let p = build_patch("n", &h, &[(0, vec![1, 2, 3, 4, 5])]);
    assert_eq!(body(&p), d);
    // only b -> B: "c" stays the unterminated last line
    let p = build_patch("n", &h, &[(0, vec![1, 3])]);
    assert_eq!(body(&p), "@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n\\ No newline at end of file\n");
    // only "+d": "c" must gain a newline before "d" can follow
    let p = build_patch("n", &h, &[(0, vec![5])]);
    assert_eq!(body(&p), "@@ -1,3 +1,4 @@\n a\n b\n-c\n\\ No newline at end of file\n+c\n+d\n\\ No newline at end of file\n");
}

#[test]
fn build_patch_quotes_unusual_paths() {
    let h = parse_hunks("@@ -1 +1 @@\n-a\n+b\n");
    let p = build_patch("폴더/a \"b\".txt", &h, &[(0, vec![0, 1])]);
    let first = p.lines().next().unwrap();
    assert!(first.starts_with("diff --git \"a/"), "{first}");
    assert!(p.contains("--- \"a/\\355\\217\\264\\353\\215\\224/a \\\"b\\\".txt\"\n"), "{p}");
    let p = build_patch("plain.txt", &h, &[(0, vec![0, 1])]);
    assert!(p.contains("--- a/plain.txt\n+++ b/plain.txt\n"));
}
