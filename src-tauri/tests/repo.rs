mod common;
use common::TestRepo;
use git_diff_tools_lib::git::open_repo;
use git_diff_tools_lib::watcher::is_relevant;
use std::path::Path;

#[test]
fn open_repo_returns_toplevel_from_subdir() {
    let r = TestRepo::new();
    r.write("sub/dir/f", "x");
    let top = open_repo(&r.path().join("sub/dir")).unwrap();
    assert_eq!(std::fs::canonicalize(&top).unwrap(), std::fs::canonicalize(r.path()).unwrap());
}

#[test]
fn open_repo_rejects_non_repo() {
    let d = tempfile::TempDir::new().unwrap();
    let e = open_repo(d.path()).unwrap_err().to_string();
    assert!(e.contains("not a git repository"), "{e}");
}

#[test]
fn watcher_ignores_noise() {
    let root = Path::new("/r");
    assert!(is_relevant(root, Path::new("/r/src/main.rs")));
    assert!(is_relevant(root, Path::new("/r/.git/HEAD")));
    assert!(is_relevant(root, Path::new("/r/.git/refs/heads/main")));
    assert!(is_relevant(root, Path::new("/r/.git/index")));
    assert!(!is_relevant(root, Path::new("/r/.git/index.lock")));
    assert!(!is_relevant(root, Path::new("/r/.git/objects/ab/cdef")));
    assert!(!is_relevant(root, Path::new("/r/.git/logs/HEAD")));
    assert!(!is_relevant(root, Path::new("/r/node_modules/x/y.js")));
    assert!(!is_relevant(root, Path::new("/r/target/debug/foo")));
}

#[test]
fn watcher_detects_ref_changes() {
    use git_diff_tools_lib::watcher::touches_refs;
    let root = Path::new("/r");
    assert!(touches_refs(root, Path::new("/r/.git/HEAD")));
    assert!(touches_refs(root, Path::new("/r/.git/refs/heads/main")));
    assert!(touches_refs(root, Path::new("/r/.git/packed-refs")));
    assert!(touches_refs(root, Path::new("/r/.git/MERGE_HEAD")));
    assert!(!touches_refs(root, Path::new("/r/.git/index")));
    assert!(!touches_refs(root, Path::new("/r/src/main.rs")));
}
