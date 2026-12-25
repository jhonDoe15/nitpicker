use super::{is_scanned, scan};

#[test]
fn leaves_out_declarations_and_versioned_classes() {
    assert!(is_scanned("com/lib/Queue.class"));
    assert!(is_scanned("com/lib/not-package-info.class"));
    for name in [
        "module-info.class",
        "com/lib/package-info.class",
        "META-INF/versions/17/com/lib/Queue.class",
        "com/lib/notes.txt",
    ] {
        assert!(!is_scanned(name), "{name}");
    }
}

#[test]
fn leaves_a_file_that_is_no_archive_to_the_caller() {
    assert!(scan(std::path::Path::new(file!())).is_none());
}
