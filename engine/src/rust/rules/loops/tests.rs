use super::early_exit::WorkBeforeEarlyExit;
use super::front_shift::VecFrontShift;
use super::keyed_scan::RepeatedKeyedScan;
use super::pairing::FilteredPositionalPairing;
use crate::rust::rules::{lines, messages, places};

const EXITS: &str = r#"
fn sizes(paths: &[PathBuf]) -> Vec<usize> {
    let mut sizes = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        if !path.ends_with(".rs") {
            continue;
        }
        sizes.push(text.len());
    }
    paths.iter().filter_map(|path| {
        let parsed = parse_file(path)?;
        if path.starts_with("target") { return None; }
        Some(parsed)
    }).count();
    for path in paths {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        if text.is_empty() {
            continue;
        }
        let other = std::fs::read_to_string(path).unwrap_or_default();
        if queue.pop().is_some() {
            continue;
        }
        let names: Vec<_> = path.iter().collect();
        if path.is_dir() {
            log(path);
        }
    }
    sizes
}
"#;

#[test]
fn expensive_work_before_a_cheap_exit_is_reported() {
    assert_eq!(lines(&WorkBeforeEarlyExit, "src/a.rs", EXITS), [5, 12]);
    let found = messages(&WorkBeforeEarlyExit, EXITS);
    assert!(
        found[0].contains("`std::fs::read_to_string(path)` runs for every element"),
        "{}",
        found[0]
    );
}

const SCANS: &str = r#"
fn owners(files: &[File], people: &[Person]) -> Vec<String> {
    let mut found = Vec::new();
    for file in files {
        if let Some(owner) = people.iter().find(|person| person.id == file.owner) {
            found.push(owner.name.clone());
        }
        let count = people.iter().filter(|person| file.readers.contains(&person.id)).count();
        let same = files.iter().filter(|other| other.owner == file.owner).count();
    }
    files.iter().map(|file| people.iter().position(|person| file.owner == person.id)).count();
    for file in files {
        let local: Vec<Person> = load(file);
        let hit = local.iter().any(|person| person.id == file.owner);
        let fixed = people.iter().any(|person| person.id == 7);
    }
    found
}
"#;

#[test]
fn scans_by_a_key_of_the_element_are_reported() {
    assert_eq!(lines(&RepeatedKeyedScan::default(), "src/a.rs", SCANS), [5, 11]);
    assert!(
        messages(&RepeatedKeyedScan::default(), SCANS)[0].contains("`people` is scanned for every element of `files`")
    );
}

const PAIRS: &str = r#"
fn pairs(names: Vec<String>, sizes: Vec<u64>) -> Vec<(String, u64)> {
    let kept: Vec<&String> = names.iter().filter(|name| !name.is_empty()).collect();
    let wrong: Vec<_> = kept.iter().zip(sizes.iter()).collect();
    let lengths: Vec<usize> = kept.iter().map(|name| name.len()).collect();
    let right: Vec<_> = kept.iter().zip(lengths.iter()).collect();
    for i in 0..kept.len() {
        let pair = (kept[i], sizes[i]);
    }
    let at = kept.iter().position(|name| name.starts_with('a')).unwrap_or(0);
    let size = sizes[at];
    let mut rows = sizes.clone();
    rows.retain(|size| *size > 0);
    let zipped: Vec<_> = std::iter::zip(&names, &rows).collect();
    Vec::new()
}
"#;

#[test]
fn filtered_lists_paired_by_position_are_reported() {
    assert_eq!(lines(&FilteredPositionalPairing, "src/a.rs", PAIRS), [4, 8, 11, 14]);
    assert!(messages(&FilteredPositionalPairing, PAIRS)[1].contains("`sizes[i]` reads a position of `kept`"));
}

const MORE_PAIRS: &str = r#"
fn chained(a: &[Row], b: &[u32]) {
    let pairs: Vec<_> = a.iter().filter(|row| row.ok).zip(b.iter()).collect();
    let fine: Vec<_> = a.iter().zip(b.iter()).filter(|(row, _)| row.ok).collect();
    let kept: Vec<&Row> = a.iter().filter(|row| row.ok).collect();
    for (i, row) in kept.iter().enumerate() {
        let size = b[i];
    }
    let counts: Vec<_> = a.iter().map(|row| row.parts.iter().filter(|part| part.ok).count()).zip(b.iter()).collect();
}
"#;

#[test]
fn chained_filters_and_enumerated_positions_are_reported() {
    assert_eq!(lines(&FilteredPositionalPairing, "src/a.rs", MORE_PAIRS), [3, 7]);
}

const ALIGNED: &str = r#"
fn filtered_inside_an_entry(groups: &[Vec<Option<u32>>], totals: Vec<u32>) {
    let kept: Vec<Vec<u32>> = groups.iter().map(|group| group.iter().filter_map(|item| *item).collect()).collect();
    for (row, total) in kept.into_iter().zip(totals) {}
}
fn lengths_checked_first(parameters: &[Node], children: Vec<Node>) {
    let arguments: Vec<Node> = children.into_iter().filter(|child| !child.is_comment()).collect();
    if (arguments.len() != parameters.len()) || parameters.is_empty() {
        return;
    }
    for (parameter, argument) in parameters.iter().zip(&arguments) {}
    for i in 0..arguments.len() {
        let pair = (arguments[i], parameters[i]);
    }
}
"#;

const STILL_MISALIGNED: &str = r#"
fn flattened(groups: &[Vec<Option<u32>>], totals: Vec<u32>) {
    let kept: Vec<u32> = groups.iter().flat_map(|group| group.iter().filter_map(|item| *item)).collect();
    for pair in kept.iter().zip(&totals) {}
}
fn an_optional_list(group: Option<Vec<u32>>, totals: Vec<u32>) {
    let kept: Vec<u32> = group.map(|items| items.iter().filter(|item| **item > 0).collect()).unwrap_or_default();
    for pair in kept.iter().zip(&totals) {}
}
fn only_logged(parameters: &[Node], children: Vec<Node>) {
    let arguments: Vec<Node> = children.into_iter().filter(|child| !child.is_comment()).collect();
    if arguments.len() != parameters.len() {
        warn();
    }
    for pair in parameters.iter().zip(&arguments) {}
}
fn checked_in_one_branch(parameters: &[Node], children: Vec<Node>, strict: bool) {
    let arguments: Vec<Node> = children.into_iter().filter(|child| !child.is_comment()).collect();
    if strict {
        if arguments.len() != parameters.len() {
            return;
        }
    }
    for pair in parameters.iter().zip(&arguments) {}
}
fn shrunk_after_the_check(parameters: &[Node], mut arguments: Vec<Node>) {
    if arguments.len() != parameters.len() {
        return;
    }
    arguments.retain(|child| !child.is_comment());
    for pair in parameters.iter().zip(&arguments) {}
}
fn bound_again_after_the_check(parameters: &[Node], arguments: Vec<Node>) {
    if arguments.len() != parameters.len() {
        return;
    }
    let arguments: Vec<Node> = arguments.into_iter().filter(|child| !child.is_comment()).collect();
    for pair in parameters.iter().zip(&arguments) {}
}
fn popped_after_the_check(parameters: &[Node], mut arguments: Vec<Node>) {
    arguments.retain(|child| !child.is_comment());
    if arguments.len() != parameters.len() {
        return;
    }
    arguments.pop();
    for pair in parameters.iter().zip(&arguments) {}
}
fn flattened_after_the_map(groups: &[Vec<u32>], totals: Vec<u32>) {
    let kept: Vec<u32> = groups.iter().map(|group| group.iter().filter(|item| **item > 0)).flatten().collect();
    for pair in kept.iter().zip(&totals) {}
}
fn an_option_picked_from_an_iterator(groups: &[Vec<u32>], totals: Vec<u32>) {
    let kept: Vec<u32> = groups.iter().next().map(|g| g.iter().filter(|i| **i > 0).collect()).unwrap_or_default();
    for pair in kept.iter().zip(&totals) {}
}
"#;

#[test]
fn lists_that_keep_one_entry_each_or_were_measured_are_not_reported() {
    assert!(lines(&FilteredPositionalPairing, "src/a.rs", ALIGNED).is_empty());
    assert_eq!(
        lines(&FilteredPositionalPairing, "src/a.rs", STILL_MISALIGNED),
        [4, 8, 15, 24, 31, 38, 46, 50, 54]
    );
}

const MORE_EXITS: &str = r#"
fn lines(reader: &mut Reader, rows: &[Row]) {
    loop {
        let line = reader.read_line(&mut buffer);
        if done { break; }
    }
    for row in rows {
        let all: Vec<_> = row.items.iter().collect();
        if row.skip { continue; }
    }
}
"#;

#[test]
fn reads_with_effects_and_plain_collects_are_left_alone() {
    assert!(lines(&WorkBeforeEarlyExit, "src/a.rs", MORE_EXITS).is_empty());
}

const BOUNDED: &str = r#"
fn bounded(files: &[File], people: &[Person]) {
    for file in files.iter().take(2) {
        let hit = people.iter().find(|person| person.id == file.owner);
    }
    for file in &files[..3] {
        let hit = people.iter().find(|person| person.id == file.owner);
    }
}
"#;

#[test]
fn scans_in_short_loops_are_left_alone() {
    assert!(lines(&RepeatedKeyedScan::default(), "src/a.rs", BOUNDED).is_empty());
}

const IN_MACROS: &str = r#"
fn sizes(paths: &[PathBuf]) {
    println!("{}", paths.iter().filter_map(|path| {
        let parsed = parse_file(path)?;
        if path.starts_with("target") { return None; }
        Some(parsed)
    }).count());
}
fn owners(files: &[File], people: &[Person]) {
    for file in files {
        println!("{:?}", people.iter().find(|person| person.id == file.owner));
    }
}
fn pairs(names: Vec<String>, sizes: Vec<u64>) {
    let kept: Vec<&String> = names.iter().filter(|name| !name.is_empty()).collect();
    println!("{:?}", kept.iter().zip(sizes.iter()).collect::<Vec<_>>());
}
"#;

#[test]
fn findings_inside_macro_arguments_point_at_their_place_in_the_file() {
    assert_eq!(places(&WorkBeforeEarlyExit, IN_MACROS), [(4, 22)]);
    assert_eq!(places(&RepeatedKeyedScan::default(), IN_MACROS), [(11, 26)]);
    assert_eq!(places(&FilteredPositionalPairing, IN_MACROS), [(16, 22)]);
}

const FRONT_SHIFTS: &str = r#"
fn drain(start: Vec<Node>, rows: &mut Vec<Row>, state: &mut State) -> Vec<u32> {
    let mut worklist = start;
    while !worklist.is_empty() {
        let current = worklist.remove(0);
        worklist.extend(next(current));
    }
    let mut pending = vec![1, 2, 3];
    while let Some(x) = (!pending.is_empty()).then(|| pending.remove(0)) {
        use_it(x);
    }
    let mut out = Vec::new();
    for row in rows.iter() {
        out.insert(0, row.id);
    }
    loop {
        if rows.is_empty() || rows[0].keep { break; }
        rows.remove(0);
    }
    for _ in 0..3 {
        state.queue.remove(0);
    }
    out
}
impl Queue {
    fn run(&mut self) {
        while !self.items.is_empty() {
            self.items.remove(0);
        }
    }
}
"#;

#[test]
fn front_removals_and_inserts_in_a_loop_are_reported() {
    assert_eq!(lines(&VecFrontShift, "src/a.rs", FRONT_SHIFTS), [5, 9, 14, 18, 21, 28]);
    let found = messages(&VecFrontShift, FRONT_SHIFTS);
    assert!(
        found[0].contains("`worklist.remove(0)` runs on every pass of the loop and shifts every element of `worklist`"),
        "{}",
        found[0]
    );
    assert!(lines(&VecFrontShift, "src/tests.rs", FRONT_SHIFTS).is_empty());
}

const FRONT_GUARDS: &str = r#"
fn guards(rows: Vec<Row>, lists: &mut [Vec<u8>], deque: &mut VecDeque<u8>, pending: Vec<Vec<u8>>) {
    let mut first = rows.clone();
    first.remove(0);
    for row in &rows {
        let mut parts = row.split();
        parts.remove(0);
        row.cells.remove(0);
    }
    for i in 0..lists.len() {
        lists[i].remove(0);
    }
    for item in pending.remove(0) {
        use_it(item);
    }
    let mut queue: VecDeque<u8> = VecDeque::new();
    let mut small = smallvec![1, 2];
    let mut map = HashMap::new();
    loop {
        queue.remove(0);
        deque.remove(0);
        small.remove(0);
        map.insert(0, 1);
        first.remove(1);
        first.swap_remove(0);
        first.drain(..1);
        first.insert(0);
        remove(0);
        if done() { break; }
    }
    first.remove(0);
}
"#;

#[test]
fn fresh_vectors_one_off_removals_and_cheap_fronts_are_left_alone() {
    assert!(lines(&VecFrontShift, "src/a.rs", FRONT_GUARDS).is_empty());
}

const FRONT_IN_MACROS: &str = r#"
fn trim(mut lines: Vec<String>) {
    loop {
        println!("{:?}", lines.remove(0));
    }
}
"#;

#[test]
fn front_removals_inside_macro_arguments_point_at_their_place_in_the_file() {
    assert_eq!(places(&VecFrontShift, FRONT_IN_MACROS), [(4, 26)]);
}
