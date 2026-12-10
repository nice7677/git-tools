mod common;
use common::TestRepo;
use git_diff_tools_lib::git::content::file_content;
use git_diff_tools_lib::git::types::FileContent;

#[test]
fn content_head_vs_worktree() {
    let r = TestRepo::new();
    r.write("한글.txt", "old\n");
    r.commit_all("init");
    r.write("한글.txt", "new\n");
    assert_eq!(file_content(r.path(), Some("HEAD"), "한글.txt").unwrap(), FileContent::Text { text: "old\n".into() });
    assert_eq!(file_content(r.path(), None, "한글.txt").unwrap(), FileContent::Text { text: "new\n".into() });
}

#[test]
fn content_missing_in_head_for_new_file() {
    let r = TestRepo::new();
    r.write("a", "a");
    r.commit_all("init");
    r.write("new.txt", "n");
    assert_eq!(file_content(r.path(), Some("HEAD"), "new.txt").unwrap(), FileContent::Missing);
    assert_eq!(file_content(r.path(), None, "gone.txt").unwrap(), FileContent::Missing);
}

#[test]
fn content_binary_detected() {
    let r = TestRepo::new();
    std::fs::write(r.path().join("img.bin"), [0u8, 1, 2, 3, 0, 255]).unwrap();
    r.commit_all("bin");
    assert_eq!(file_content(r.path(), Some("HEAD"), "img.bin").unwrap(), FileContent::Binary);
    assert_eq!(file_content(r.path(), None, "img.bin").unwrap(), FileContent::Binary);
}

#[test]
fn content_too_large() {
    let r = TestRepo::new();
    r.write("big.txt", &"x".repeat(6 * 1024 * 1024));
    assert!(matches!(file_content(r.path(), None, "big.txt").unwrap(), FileContent::TooLarge { .. }));
}

#[test]
fn content_head_in_empty_repo_is_missing() {
    let r = TestRepo::new();
    r.write("a", "a");
    assert_eq!(file_content(r.path(), Some("HEAD"), "a").unwrap(), FileContent::Missing);
}
