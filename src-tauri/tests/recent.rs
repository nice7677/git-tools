use git_diff_tools_lib::recent::*;

#[test]
fn recent_dedupes_and_caps_at_20() {
    let mut list = vec![];
    for i in 0..25 {
        add(&mut list, &format!("/p/{i}"), i);
    }
    assert_eq!(list.len(), 20);
    assert_eq!(list[0].path, "/p/24");
    add(&mut list, "/p/10", 100);
    assert_eq!(list.len(), 20);
    assert_eq!(list[0].path, "/p/10");
    assert_eq!(list[0].name, "10");
    assert_eq!(list.iter().filter(|p| p.path == "/p/10").count(), 1);
    remove(&mut list, "/p/10");
    assert!(!list.iter().any(|p| p.path == "/p/10"));
}

#[test]
fn recent_load_save_roundtrip() {
    let d = tempfile::TempDir::new().unwrap();
    let f = d.path().join("sub/recent.json");
    assert!(load(&f).is_empty());
    let mut list = vec![];
    add(&mut list, "/x/한글프로젝트", 5);
    save(&f, &list).unwrap();
    assert_eq!(load(&f), list);
    std::fs::write(&f, "garbage").unwrap();
    assert!(load(&f).is_empty());
}
