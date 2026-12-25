use crate::rust::rules::lines;
use crate::rust::rules::loops::front_shift::VecFrontShift;

const ONCE: &str = r#"
fn returns(names: &mut Vec<String>) -> Option<String> {
    for at in 0..9 {
        if at == 3 {
            names.insert(0, "a".to_string());
            names.truncate(4);
            return Some(names.join("."));
        }
    }
    None
}
fn breaks(rows: &mut Vec<Row>) {
    loop {
        match rows.first() {
            Some(row) if row.old => rows.insert(0, Row::new()),
            _ => rows.push(Row::new()),
        }
        break;
    }
    'rows: for row in 0..3 {
        for cell in 0..3 {
            rows.remove(0);
            break 'rows;
        }
    }
}
fn both_ways(rows: &mut Vec<Row>) -> usize {
    while rows.len() > 3 {
        rows.remove(0);
        if rows.is_empty() { return 1; } else { panic!("left"); }
    }
    0
}
fn another_list(mut wanted: Condition) {
    while wanted.is_not() {
        wanted = wanted.children.remove(0);
    }
    let mut rows = first();
    for page in pages() {
        rows.remove(0);
        rows = page.rows();
    }
}
fn ends(rows: &mut Vec<Row>) {
    for _ in 0..9 {
        rows.remove(0);
        leave_with("done");
    }
    for _ in 0..9 {
        rows.remove(0);
        std::process::exit(1);
    }
}
fn leave_with(text: &str) -> ! { panic!("{text}") }
"#;

const AGAIN: &str = r#"
fn some_paths(rows: &mut Vec<Row>) {
    loop {
        rows.remove(0);
        if rows.is_empty() { break; }
    }
    for row in 0..9 {
        rows.remove(0);
        if row == 3 { continue; }
        return;
    }
    for row in 0..9 {
        for cell in 0..9 {
            rows.remove(0);
            break;
        }
    }
    for row in 0..9 {
        let kept = || { rows.remove(0); };
        kept();
    }
}
fn from_itself(mut rows: Vec<Row>) {
    while rows.len() > 1 {
        rows.remove(0);
        rows = rows.into_iter().rev().collect();
    }
    while rows.len() > 1 {
        rows.remove(0);
        if late() { rows = other(); }
    }
    while rows.len() > 1 {
        rows.remove(0);
        if late() { continue; }
        rows = other();
    }
    while rows.len() > 1 {
        let row = rows.remove(0);
        row.abort();
    }
    while rows.len() > 1 {
        rows.remove(0);
        let same = rows;
        let again = same;
        rows = again;
    }
}
"#;

#[test]
fn a_shift_that_ends_its_loop_or_moves_on_to_another_list_is_left_alone() {
    assert!(
        lines(&VecFrontShift, "src/a.rs", ONCE).is_empty(),
        "{:?}",
        lines(&VecFrontShift, "src/a.rs", ONCE)
    );
}

#[test]
fn a_shift_that_can_run_again_is_reported() {
    assert_eq!(
        lines(&VecFrontShift, "src/a.rs", AGAIN),
        [4, 8, 14, 19, 25, 29, 33, 38, 42]
    );
}
