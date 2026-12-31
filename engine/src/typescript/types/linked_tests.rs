use super::*;

#[test]
fn projects_in_any_folder_ask_one_session_until_it_fails() {
    let folder = std::env::temp_dir().join(format!("nitpicker-linked-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let compiler = folder.join("tsc");
    std::fs::write(&compiler, "").unwrap();
    let opened = |project: &str| Linked::open(&compiler, &folder.join(project)).expect("a session");
    let first = opened("one");
    let second = opened("two");
    assert!(Arc::ptr_eq(&first.0, &second.0));
    second.retire();
    let third = opened("one");
    assert!(!Arc::ptr_eq(&first.0, &third.0));
    first.retire();
    assert!(
        Arc::ptr_eq(&third.0, &opened("two").0),
        "an old session retires only itself"
    );
    let _ = std::fs::remove_dir_all(folder);
}
