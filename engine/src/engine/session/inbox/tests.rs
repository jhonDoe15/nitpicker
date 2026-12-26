use super::*;

fn quiet(folder: &Path) -> Inbox {
    Inbox {
        folder: folder.to_path_buf(),
        beating: Arc::new(AtomicBool::new(false)),
        listed: Cell::new(None),
        seen: Cell::new(Look::Changed),
        finish: Cell::new(false),
    }
}

#[cfg(unix)]
#[test]
fn the_folder_is_listed_again_only_after_a_change_or_a_pause() {
    let folder = std::env::temp_dir().join(format!("np-inbox-look-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("folder");
    let inbox = quiet(&folder);
    let stamped = |time: SystemTime| {
        std::fs::File::open(&folder)
            .and_then(|opened| opened.set_modified(time))
            .expect("time");
    };
    let later = Instant::now() + Duration::from_secs(60);
    let listed_at = |at: Instant| inbox.listed.set(inbox.listed.get().map(|(time, _)| (time, at)));
    let earlier = Instant::now()
        .checked_sub(RELISTED)
        .expect("the machine runs for a while");
    stamped(SystemTime::now() + Duration::from_secs(60));
    assert_eq!(inbox.look(), Look::Changed);
    assert_eq!(inbox.listed.get(), None, "a file may still arrive under the same time");
    stamped(SystemTime::now() - Duration::from_secs(9));
    assert_eq!(inbox.look(), Look::Changed);
    listed_at(later);
    assert_eq!(inbox.look(), Look::Same);
    stamped(SystemTime::now() - Duration::from_secs(8));
    assert_eq!(inbox.look(), Look::Changed, "another time");
    listed_at(earlier);
    assert_eq!(inbox.look(), Look::Changed, "listed too long ago");
    std::fs::remove_dir_all(&folder).expect("removed");
    assert_eq!(inbox.look(), Look::Gone);
}

#[test]
fn requests_are_taken_by_kind_and_then_by_age() {
    let folder = std::env::temp_dir().join(format!("np-inbox-take-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("folder");
    let inbox = quiet(&folder);
    for (age, name) in [
        "x.two.json",
        "b.one.json",
        "a.one.json",
        "a.answer.json",
        "c.one.json.part",
    ]
    .iter()
    .enumerate()
    {
        let file = std::fs::File::create(folder.join(name)).expect("file");
        file.set_modified(UNIX_EPOCH + Duration::from_secs(1000 + age as u64))
            .expect("time");
    }
    let suffixes = ["one.json", "two.json"];
    let taken: Vec<(usize, String)> = inbox
        .take(&suffixes)
        .into_iter()
        .map(|(kind, id, _)| (kind, id))
        .collect();
    assert_eq!(taken, [(0, "b".into()), (0, "a".into()), (1, "x".into())]);
    assert!(inbox.take(&suffixes).is_empty());
    let _ = std::fs::remove_dir_all(folder);
}
