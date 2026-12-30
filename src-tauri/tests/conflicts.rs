mod common;
use common::TestRepo;
use git_tools_lib::git::conflicts::*;
use git_tools_lib::git::status::status;

fn conflicted(r: &TestRepo, path: &str, base: Option<&str>, ours: &str, theirs: &str) {
    if let Some(b) = base { r.write(path, b); }
    r.write("keep.txt", "k");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    r.write(path, theirs);
    r.commit_all("theirs");
    r.git(&["checkout", "-q", "main"]);
    r.write(path, ours);
    r.commit_all("ours");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
}

#[test]
fn conflict_versions_modify_modify() {
    let r = TestRepo::new();
    conflicted(&r, "한글 파일.txt", Some("a\nb\nc\n"), "a\nOURS\nc\n", "a\nTHEIRS\nc\n");
    let v = conflict_versions(r.path(), "한글 파일.txt").unwrap();
    assert_eq!(v.base.as_deref(), Some("a\nb\nc\n"));
    assert_eq!(v.ours.as_deref(), Some("a\nOURS\nc\n"));
    assert_eq!(v.theirs.as_deref(), Some("a\nTHEIRS\nc\n"));
    assert!(v.merged.contains("<<<<<<< Yours\nOURS\n||||||| Base\nb\n=======\nTHEIRS\n>>>>>>> Theirs\n"), "{}", v.merged);
    assert!(v.merged.starts_with("a\n"));
}

#[test]
fn conflict_versions_add_add() {
    let r = TestRepo::new();
    conflicted(&r, "new.txt", None, "ours\n", "theirs\n");
    let v = conflict_versions(r.path(), "new.txt").unwrap();
    assert_eq!(v.base, None);
    assert_eq!(v.ours.as_deref(), Some("ours\n"));
    assert!(v.merged.contains("<<<<<<< Yours"));
}

#[test]
fn resolve_conflict_writes_and_stages() {
    let r = TestRepo::new();
    conflicted(&r, "f.txt", Some("b\n"), "o\n", "t\n");
    resolve_conflict(r.path(), "f.txt", "resolved\n").unwrap();
    assert_eq!(r.read("f.txt"), "resolved\n");
    let s = status(r.path()).unwrap();
    assert!(s.iter().all(|c| c.path != "f.txt" || c.kind != git_tools_lib::git::types::ChangeKind::Conflicted), "{s:?}");
}

#[test]
fn accept_theirs_resolves() {
    let r = TestRepo::new();
    conflicted(&r, "f.txt", Some("b\n"), "o\n", "t\n");
    accept_side(r.path(), &["f.txt".into()], "theirs").unwrap();
    assert_eq!(r.read("f.txt"), "t\n");
    assert!(accept_side(r.path(), &["f.txt".into()], "bogus").is_err());
}

#[test]
fn accept_theirs_deletion_stages_delete() {
    let r = TestRepo::new();
    r.write("f.txt", "b\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    r.git(&["rm", "-q", "f.txt"]);
    r.git(&["commit", "-q", "-m", "del"]);
    r.git(&["checkout", "-q", "main"]);
    r.write("f.txt", "changed\n");
    r.commit_all("mod");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    let v = conflict_versions(r.path(), "f.txt").unwrap();
    assert_eq!(v.theirs, None);
    accept_side(r.path(), &["f.txt".into()], "theirs").unwrap();
    assert!(!r.path().join("f.txt").exists());
    let s = status(r.path()).unwrap();
    let f = s.iter().find(|c| c.path == "f.txt").unwrap();
    assert_eq!(f.kind, git_tools_lib::git::types::ChangeKind::Deleted);
}

#[test]
fn conflict_sides_report_per_side_status() {
    use git_tools_lib::git::conflicts::{conflict_sides, SideStatus};
    let r = TestRepo::new();
    r.write("both.txt", "b\n");
    r.write("gone.txt", "g\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    r.write("both.txt", "theirs\n");
    r.git(&["rm", "-q", "gone.txt"]);
    r.write("added.txt", "theirs\n");
    r.commit_all("feat");
    r.git(&["checkout", "-q", "main"]);
    r.write("both.txt", "ours\n");
    r.write("gone.txt", "changed\n");
    r.write("added.txt", "ours\n");
    r.commit_all("main");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    let s = conflict_sides(r.path()).unwrap();
    let get = |p: &str| s.iter().find(|c| c.path == p).unwrap_or_else(|| panic!("{p} missing in {s:?}"));
    assert_eq!((get("both.txt").ours, get("both.txt").theirs), (SideStatus::Modified, SideStatus::Modified));
    assert_eq!((get("gone.txt").ours, get("gone.txt").theirs), (SideStatus::Modified, SideStatus::Deleted));
    assert_eq!((get("added.txt").ours, get("added.txt").theirs), (SideStatus::Added, SideStatus::Added));
}

/// Both `[id].txt` and `i.txt` are in conflict; as a pattern the first name matches the second.
fn bracket_conflict() -> TestRepo {
    let r = TestRepo::new();
    let all = |r: &TestRepo, text: &str| ["[id].txt", "i.txt"].iter().for_each(|f| r.write(f, text));
    all(&r, "base\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    all(&r, "theirs\n");
    r.commit_all("theirs");
    r.git(&["checkout", "-q", "main"]);
    all(&r, "ours\n");
    r.commit_all("ours");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    r
}

fn still_conflicted(r: &TestRepo) -> Vec<String> {
    let all = git_tools_lib::git::status::status(r.path()).unwrap();
    all.into_iter().filter(|c| c.kind == git_tools_lib::git::types::ChangeKind::Conflicted).map(|c| c.path).collect()
}

#[test]
fn accept_side_takes_a_name_literally() {
    for side in ["ours", "theirs"] {
        let r = bracket_conflict();
        accept_side(r.path(), &["[id].txt".into()], side).unwrap();
        assert_eq!(still_conflicted(&r), ["i.txt"], "accept {side}");
        assert!(r.read("i.txt").contains("<<<<<<<"), "{}", r.read("i.txt"));
    }
}

#[test]
fn resolve_takes_a_name_literally() {
    let r = bracket_conflict();
    resolve_conflict(r.path(), "[id].txt", "done\n").unwrap();
    assert_eq!(still_conflicted(&r), ["i.txt"]);
}

#[test]
fn accept_a_deletion_takes_a_name_literally() {
    let r = TestRepo::new();
    for f in ["[id].txt", "i.txt"] {
        r.write(f, "base\n");
    }
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    std::fs::remove_file(r.path().join("[id].txt")).unwrap();
    r.commit_all("theirs");
    r.git(&["checkout", "-q", "main"]);
    r.write("[id].txt", "ours\n");
    r.commit_all("ours");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    accept_side(r.path(), &["[id].txt".into()], "theirs").unwrap();
    assert!(r.path().join("i.txt").exists(), "a file that was not selected was deleted");
}

fn conflicted_bytes(r: &TestRepo, path: &str, sides: [&[u8]; 3]) {
    let set = |b: &[u8], msg: &str| {
        std::fs::write(r.path().join(path), b).unwrap();
        r.commit_all(msg);
    };
    set(sides[0], "base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    set(sides[2], "theirs");
    r.git(&["checkout", "-q", "main"]);
    set(sides[1], "ours");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
}

fn on_disk(r: &TestRepo, path: &str) -> Vec<u8> {
    std::fs::read(r.path().join(path)).unwrap()
}

/// "// 한글 주석\r\n", then "이쪽" / "저쪽" / "base", then "// 끝\r\n"
const KR: [&[u8]; 3] = [
    b"// \xc7\xd1\xb1\xdb \xc1\xd6\xbc\xae\r\nbase\r\n// \xb3\xa1\r\n",
    b"// \xc7\xd1\xb1\xdb \xc1\xd6\xbc\xae\r\n\xc0\xcc\xc2\xca\r\n// \xb3\xa1\r\n",
    b"// \xc7\xd1\xb1\xdb \xc1\xd6\xbc\xae\r\n\xc0\xfa\xc2\xca\r\n// \xb3\xa1\r\n",
];

#[test]
fn a_korean_file_is_read_and_saved_in_its_encoding() {
    let r = TestRepo::new();
    conflicted_bytes(&r, "Kr.java", KR);
    let v = conflict_versions(r.path(), "Kr.java").unwrap();
    assert_eq!(v.ours.as_deref(), Some("// 한글 주석\r\n이쪽\r\n// 끝\r\n"));
    assert_eq!(v.theirs.as_deref(), Some("// 한글 주석\r\n저쪽\r\n// 끝\r\n"));
    assert!(v.merged.starts_with("// 한글 주석\r\n<<<<<<< Yours\r\n이쪽"), "{}", v.merged);
    // a syllable that only the wider CP949 has goes along
    resolve_conflict(r.path(), "Kr.java", "// 한글 주석\r\n이쪽 똠\r\n// 끝\r\n").unwrap();
    assert_eq!(on_disk(&r, "Kr.java"), b"// \xc7\xd1\xb1\xdb \xc1\xd6\xbc\xae\r\n\xc0\xcc\xc2\xca \x8cc\r\n// \xb3\xa1\r\n");
    assert!(status(r.path()).unwrap().iter().all(|c| c.kind != git_tools_lib::git::types::ChangeKind::Conflicted));
}

#[test]
fn a_character_the_encoding_lacks_is_told_and_nothing_is_saved() {
    let r = TestRepo::new();
    conflicted_bytes(&r, "Kr.java", KR);
    let before = on_disk(&r, "Kr.java");
    let e = resolve_conflict(r.path(), "Kr.java", "// 한글 😀\r\n").unwrap_err().to_string();
    assert!(e.contains("😀") && e.contains("EUC-KR"), "{e}");
    assert_eq!(on_disk(&r, "Kr.java"), before);
    assert_eq!(still_conflicted(&r), ["Kr.java"]);
}

/// Both to read and to save: a guess would damage the file.
#[test]
fn an_encoding_that_is_not_certain_is_told_and_nothing_is_saved() {
    let utf8 = "// 한글 주석\r\n저쪽\r\n// 끝\r\n".as_bytes();
    let cases: Vec<(&str, [&[u8]; 3])> = vec![
        ("the sides differ", [KR[0], KR[1], utf8]),
        ("the base differs", [utf8, KR[1], KR[2]]),
        ("Latin-1", [b"caf\xe9 a\n", b"caf\xe9 b\n", b"caf\xe9 c\n"]),
        // こんにちは世界 in Shift_JIS and EUC-JP
        ("Shift_JIS", [b"\x82\xb1\x82\xf1\x82\xc9\x82\xbf\x82\xcd\x90\xa2\x8aE a\n", b"\x82\xb1\x82\xf1\x82\xc9\x82\xbf\x82\xcd\x90\xa2\x8aE b\n", b"\x82\xb1\x82\xf1\x82\xc9\x82\xbf\x82\xcd\x90\xa2\x8aE c\n"]),
        ("EUC-JP", [b"\xa4\xb3\xa4\xf3\xa4\xcb\xa4\xc1\xa4\xcf\xc0\xa4\xb3\xa6 a\n", b"\xa4\xb3\xa4\xf3\xa4\xcb\xa4\xc1\xa4\xcf\xc0\xa4\xb3\xa6 b\n", b"\xa4\xb3\xa4\xf3\xa4\xcb\xa4\xc1\xa4\xcf\xc0\xa4\xb3\xa6 c\n"]),
        // 这是中文注释 in GBK
        ("GBK", [b"\xd5\xe2\xca\xc7\xd6\xd0\xce\xc4\xd7\xa2\xca\xcd a\n", b"\xd5\xe2\xca\xc7\xd6\xd0\xce\xc4\xd7\xa2\xca\xcd b\n", b"\xd5\xe2\xca\xc7\xd6\xd0\xce\xc4\xd7\xa2\xca\xcd c\n"]),
        ("a broken byte", [KR[0], KR[1], b"// \xc7\xd1\xb1\xdb \xff\r\nx\r\n"]),
        ("UTF-16", [b"\xff\xfea\0\n\0", b"\xff\xfeb\0\n\0", b"\xff\xfec\0\n\0"]),
    ];
    for (what, sides) in cases {
        let r = TestRepo::new();
        conflicted_bytes(&r, "f.txt", sides);
        assert_eq!(still_conflicted(&r), ["f.txt"], "{what}");
        let before = on_disk(&r, "f.txt");
        let e = conflict_versions(r.path(), "f.txt").map(|v| v.merged).expect_err(what).to_string();
        assert!(e.contains("encoding"), "{what}: {e}");
        assert!(resolve_conflict(r.path(), "f.txt", "x\n").is_err(), "{what}");
        assert_eq!(on_disk(&r, "f.txt"), before, "{what}");
        assert_eq!(still_conflicted(&r), ["f.txt"], "{what}");
        // the way out that is offered
        accept_side(r.path(), &["f.txt".into()], "theirs").unwrap();
        assert_eq!(on_disk(&r, "f.txt"), sides[2], "{what}");
    }
}

#[test]
fn utf8_files_are_saved_as_before() {
    let r = TestRepo::new();
    conflicted_bytes(&r, "f.txt", ["\u{feff}한글\nbase\n".as_bytes(), "\u{feff}한글\n이쪽\n".as_bytes(), "\u{feff}한글\n저쪽\n".as_bytes()]);
    let v = conflict_versions(r.path(), "f.txt").unwrap();
    assert!(v.merged.starts_with("한글\n"), "the mark is not part of the text: {:?}", v.merged);
    resolve_conflict(r.path(), "f.txt", "한글 😀\n").unwrap();
    assert_eq!(on_disk(&r, "f.txt"), "\u{feff}한글 😀\n".as_bytes());
    // no letters beyond ASCII so far: UTF-8
    let r = TestRepo::new();
    conflicted_bytes(&r, "f.txt", [b"a\n", b"b\n", b"c\n"]);
    resolve_conflict(r.path(), "f.txt", "한글\n").unwrap();
    assert_eq!(on_disk(&r, "f.txt"), "한글\n".as_bytes());
}

/// With this attribute git keeps UTF-8 and the file on the disk has another encoding.
#[test]
fn the_encoding_in_gitattributes_counts_for_the_file() {
    let r = TestRepo::new();
    r.write(".gitattributes", "*.java working-tree-encoding=EUC-KR\n*.jp working-tree-encoding=SHIFT_JIS\n");
    conflicted_bytes(&r, "Kr.java", KR);
    assert_eq!(conflict_versions(r.path(), "Kr.java").unwrap().ours.as_deref(), Some("// 한글 주석\r\n이쪽\r\n// 끝\r\n"));
    resolve_conflict(r.path(), "Kr.java", "// 한글 주석\r\n이쪽\r\n// 끝\r\n").unwrap();
    assert_eq!(on_disk(&r, "Kr.java"), KR[1]);
    assert_eq!(r.git(&["show", ":Kr.java"]), "// 한글 주석\r\n이쪽\r\n// 끝\r\n");
}

/// A conflict between two targets of a link, `link` leads to a file outside.
#[cfg(unix)]
#[test]
fn nothing_is_written_through_a_link() {
    let out = tempfile::tempdir().unwrap();
    let mine = out.path().join("mine.txt");
    std::fs::write(&mine, "mine\n").unwrap();
    let r = TestRepo::new();
    let link = r.path().join("link");
    let set = |to: &str, msg: &str| {
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(to, &link).unwrap();
        r.commit_all(msg);
    };
    set("/nowhere/base", "base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    set("/nowhere/theirs", "theirs");
    r.git(&["checkout", "-q", "main"]);
    set(mine.to_str().unwrap(), "ours");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    assert_eq!(still_conflicted(&r), ["link"]);
    let saved = resolve_conflict(r.path(), "link", "replaced\n");
    assert_eq!(std::fs::read_to_string(&mine).unwrap(), "mine\n");
    assert!(saved.unwrap_err().to_string().contains("is a link"));
    assert!(conflict_versions(r.path(), "link").map(|v| v.merged).unwrap_err().to_string().contains("is a link"));
    accept_side(r.path(), &["link".into()], "theirs").unwrap();
    assert_eq!(std::fs::read_link(&link).unwrap().to_str(), Some("/nowhere/theirs"));
    assert_eq!(std::fs::read_to_string(&mine).unwrap(), "mine\n");
}

/// The file, or a folder above it, was replaced by a link since.
#[cfg(unix)]
#[test]
fn nor_through_a_link_that_came_later() {
    let out = tempfile::tempdir().unwrap();
    std::fs::write(out.path().join("f.txt"), "mine\n").unwrap();
    for folder in [false, true] {
        let r = TestRepo::new();
        conflicted(&r, "d/f.txt", Some("b\n"), "o\n", "t\n");
        let (from, to) = if folder { ("d", out.path().to_path_buf()) } else { ("d/f.txt", out.path().join("f.txt")) };
        let at = r.path().join(from);
        if folder { std::fs::remove_dir_all(&at).unwrap() } else { std::fs::remove_file(&at).unwrap() }
        std::os::unix::fs::symlink(to, &at).unwrap();
        let saved = resolve_conflict(r.path(), "d/f.txt", "x\n");
        assert_eq!(std::fs::read_to_string(out.path().join("f.txt")).unwrap(), "mine\n", "folder: {folder}");
        assert!(saved.unwrap_err().to_string().contains("link"));
    }
}

/// Two names that differ in upper and lower case only, one of them a link: on most Macs they are one place on the disk.
/// Made from ordinary clones, by merge, cherry-pick and rebase.
#[cfg(unix)]
#[test]
fn a_file_and_a_link_in_the_same_place() {
    for (action, link_in_ours) in [("merge", false), ("cherry-pick", false), ("rebase", true)] {
        let away = tempfile::tempdir().unwrap();
        let seed = TestRepo::new();
        let put = |from: Option<&str>, name: &str, link: bool| -> String {
            match from {
                Some(rev) => seed.git(&["read-tree", rev]),
                None => seed.git(&["read-tree", "--empty"]),
            };
            let add = |mode: &str, path: &str, content: &str| {
                std::fs::write(away.path().join("content"), content).unwrap();
                let id = seed.git(&["hash-object", "-w", away.path().join("content").to_str().unwrap()]);
                seed.git(&["update-index", "--add", "--cacheinfo", &format!("{mode},{},{path}", id.trim())]);
            };
            add("100644", name, "x\n");
            if from.is_some() {
                seed.git(&["rm", "-q", "--cached", "base"]);
            }
            if link {
                seed.git(&["rm", "-q", "--cached", "d/config"]);
                add("120000", "D", ".git");
            } else {
                add("100644", "d/config", &format!("{name}\n"));
            }
            let tree = seed.git(&["write-tree"]);
            let parent: Vec<&str> = from.map_or(vec![], |f| vec!["-p", f]);
            seed.git(&[&["commit-tree", tree.trim(), "-m", name][..], &parent[..]].concat()).trim().to_string()
        };
        let base = put(None, "base", false);
        let ours = put(Some(&base), "ours", link_in_ours);
        let theirs = put(Some(&base), "theirs", !link_in_ours);
        seed.git(&["update-ref", "refs/heads/main", &ours]);
        seed.git(&["update-ref", "refs/heads/feat", &theirs]);
        let start = |n: usize| {
            let at = away.path().join(format!("{action}-{n}"));
            common::git_in(away.path(), &["clone", "-q", seed.path().to_str().unwrap(), at.to_str().unwrap()]);
            for (k, v) in [("user.name", "Tester"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")] {
                common::git_in(&at, &["config", k, v]);
            }
            let _ = std::process::Command::new("git").args([action, "origin/feat"]).current_dir(&at).output();
            let config = std::fs::read_to_string(at.join(".git/config")).unwrap();
            (at, config)
        };
        let config_of = |at: &std::path::Path| std::fs::read_to_string(at.join(".git/config")).unwrap_or_else(|_| "gone".into());
        let (at, config) = start(0);
        if !at.join("d").is_symlink() {
            return; // a disk that tells them apart
        }
        assert!(common::git_in(&at, &["ls-files", "-u"]).contains("d/config"), "{action}");
        let saved = resolve_conflict(&at, "d/config", "replaced\n");
        assert_eq!(config_of(&at), config, "{action}");
        assert!(saved.unwrap_err().to_string().contains("is a link"));
        assert!(git_tools_lib::git::commit::delete_unversioned(&at, &["d/config".into()]).is_err());
        assert_eq!(config_of(&at), config, "{action}: deleting");
        for (n, side) in ["ours", "theirs"].iter().enumerate() {
            let (at, config) = start(n + 1);
            let _ = accept_side(&at, &["d/config".into()], side);
            assert_eq!(config_of(&at), config, "{action}: {side}");
            assert!(!common::git_in(&at, &["ls-files", "-u"]).contains("d/config"), "{action}: {side} is settled");
        }
    }
}

/// `f.txt` was in conflict when it was shown, but is not any more: resolved, merge committed, merge aborted.
fn no_longer_in_conflict() -> Vec<(&'static str, TestRepo)> {
    type Way = (&'static str, fn(&TestRepo));
    let ways: [Way; 4] = [
        ("our side taken", |r| { accept_side(r.path(), &["f.txt".into()], "ours").unwrap(); }),
        ("their side taken", |r| { accept_side(r.path(), &["f.txt".into()], "theirs").unwrap(); }),
        ("committed", |r| { resolve_conflict(r.path(), "f.txt", "done\n").unwrap(); r.git(&["commit", "-q", "-m", "merged"]); }),
        ("aborted", |r| { r.git(&["merge", "--abort"]); }),
    ];
    ways.into_iter().map(|(name, way)| {
        let r = TestRepo::new();
        conflicted(&r, "f.txt", Some("b\n"), "o\n", "t\n");
        way(&r);
        assert!(still_conflicted(&r).is_empty(), "{name}");
        (name, r)
    }).collect()
}

fn state(r: &TestRepo) -> (Option<String>, String, String) {
    (std::fs::read_to_string(r.path().join("f.txt")).ok(), r.git(&["ls-files", "-s"]), r.git(&["status", "--porcelain"]))
}

#[test]
fn accepting_a_side_leaves_a_file_alone_that_is_not_in_conflict() {
    let mut changed = Vec::new();
    for side in ["ours", "theirs"] {
        for (name, r) in no_longer_in_conflict() {
            let before = state(&r);
            let left = accept_side(r.path(), &["f.txt".into()], side);
            if state(&r) != before { changed.push(format!("{name}, then {side}: {:?}", state(&r).0)); }
            else { assert_eq!(left.unwrap(), ["f.txt"], "{name}, then {side}"); }
        }
    }
    assert!(changed.is_empty(), "{changed:#?}");
}

#[test]
fn saving_a_merge_leaves_a_file_alone_that_is_not_in_conflict() {
    let mut changed = Vec::new();
    for (name, r) in no_longer_in_conflict() {
        r.write("f.txt", "newer work\n");
        let before = state(&r);
        let saved = resolve_conflict(r.path(), "f.txt", "from the merge window\n");
        if state(&r) != before { changed.push(name); }
        else { assert!(saved.unwrap_err().to_string().contains("not in conflict"), "{name}"); }
    }
    assert!(changed.is_empty(), "{changed:#?}");
}

#[test]
fn a_file_that_is_not_in_conflict_cannot_be_merged() {
    for (name, r) in no_longer_in_conflict() {
        let e = conflict_versions(r.path(), "f.txt").map(|v| v.merged).expect_err(name).to_string();
        assert!(e.contains("not in conflict"), "{name}: {e}");
    }
}

#[test]
fn the_other_files_are_still_resolved() {
    let r = bracket_conflict();
    accept_side(r.path(), &["i.txt".into()], "ours").unwrap();
    assert_eq!(accept_side(r.path(), &["i.txt".into(), "[id].txt".into()], "theirs").unwrap(), ["i.txt"]);
    assert_eq!((r.read("i.txt"), r.read("[id].txt")), ("ours\n".into(), "theirs\n".into()));
}

/// Two answers for the same file at the same time.
#[test]
fn accepting_a_side_twice_at_once_keeps_the_file() {
    for round in 0..6 {
        let r = TestRepo::new();
        conflicted(&r, "f.txt", Some("b\n"), "o\n", "t\n");
        std::thread::scope(|s| {
            for _ in 0..4 { s.spawn(|| { let _ = accept_side(r.path(), &["f.txt".into()], "ours"); }); }
        });
        assert_eq!(state(&r).0.as_deref(), Some("o\n"), "round {round}");
        assert_eq!(state(&r).2, "", "round {round}");
    }
}
