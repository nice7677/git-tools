mod common;
use common::TestRepo;
use git_tools_lib::git::blame::*;

#[test]
fn blame_lines_attributed() {
    let r = TestRepo::new();
    r.write("f.txt", "one\ntwo\n");
    r.commit_all("first");
    let first = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    r.write("f.txt", "one\nTWO\nthree\n");
    r.commit_all("second");
    let second = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    let b = blame(r.path(), "f.txt").unwrap();
    assert_eq!(b.len(), 3);
    assert_eq!(b[0].hash, first);
    assert_eq!(b[0].summary, "first");
    assert_eq!(b[1].hash, second);
    assert_eq!(b[2].hash, second);
    assert_eq!(b[0].author, "Tester");
    assert!(b[0].time > 0);
}

#[test]
fn blame_uncommitted_lines() {
    let r = TestRepo::new();
    r.write("f.txt", "one\n");
    r.commit_all("first");
    r.write("f.txt", "one\nlocal\n");
    let b = blame(r.path(), "f.txt").unwrap();
    assert_eq!(b.len(), 2);
    assert!(b[1].hash.chars().all(|c| c == '0'));
    assert_eq!(b[1].author, "Not Committed Yet");
}

#[test]
fn blame_korean_path() {
    let r = TestRepo::new();
    r.write("문서/한글 파일.md", "내용\n");
    r.commit_all("한글");
    let b = blame(r.path(), "문서/한글 파일.md").unwrap();
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].summary, "한글");
}

#[test]
fn blame_takes_a_name_literally() {
    let r = TestRepo::new();
    r.write("i.txt", "a\nb\n");
    r.write("[id].txt", "only\n");
    r.commit_all("one");
    assert_eq!(blame(r.path(), "[id].txt").unwrap().len(), 1);
}
