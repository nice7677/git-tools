mod common;
use common::TestRepo;
use git_tools_lib::git::tags::*;

fn repo() -> TestRepo {
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("one");
    r
}

#[test]
fn tags_empty() {
    assert!(list_tags(TestRepo::new().path()).unwrap().is_empty());
    assert!(list_tags(repo().path()).unwrap().is_empty());
}

#[test]
fn create_light_and_annotated_tag() {
    let r = repo();
    let head = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    create_tag(r.path(), "v1", &head, None).unwrap();
    create_tag(r.path(), "v2", "HEAD", Some("릴리스 2")).unwrap();
    let t = list_tags(r.path()).unwrap();
    let v1 = t.iter().find(|t| t.name == "v1").unwrap();
    let v2 = t.iter().find(|t| t.name == "v2").unwrap();
    assert!(!v1.annotated);
    assert_eq!(v1.target, head);
    assert!(v2.annotated);
    assert_eq!(v2.target, head);
    assert_eq!(v2.message, "릴리스 2");
    assert!(create_tag(r.path(), "v1", "HEAD", None).is_err());
}

#[test]
fn delete_tag_removes() {
    let r = repo();
    create_tag(r.path(), "v1", "HEAD", None).unwrap();
    delete_tag(r.path(), "v1").unwrap();
    assert!(list_tags(r.path()).unwrap().is_empty());
}

#[test]
fn push_tag_to_remote() {
    let remote = TestRepo::bare();
    let r = repo();
    r.git(&["remote", "add", "origin", remote.path().to_str().unwrap()]);
    create_tag(r.path(), "v1", "HEAD", Some("m")).unwrap();
    push_tag(r.path(), "origin", "v1", |_, _| {}).unwrap();
    assert!(remote.git(&["tag"]).contains("v1"));
}
