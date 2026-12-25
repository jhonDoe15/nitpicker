use crate::rust::rules::lines;
use crate::rust::rules::loops::early_exit::WorkBeforeEarlyExit;
use crate::rust::rules::loops::keyed_scan::RepeatedKeyedScan;
use crate::rust::rules::loops::pairing::FilteredPositionalPairing;

const OPTIONAL: &str = r#"
struct Holder { chosen: Option<Row>, many: Vec<Row> }
fn chosen() -> Option<Row> { None }
fn once(stored: &[Row], given: Option<&Row>, holder: &Holder) {
    let first = stored.first().cloned();
    first.filter(|first| holder.many.iter().all(|row| row.key == first.key));
    given.map(|one| stored.iter().find(|row| row.key == one.key));
    holder.chosen.as_ref().map(|one| stored.iter().find(|row| row.key == one.key));
    chosen().map(|one| stored.iter().find(|row| row.key == one.key));
    holder.many.iter().find(|row| row.old).map(|one| stored.iter().find(|row| row.key == one.key));
}
fn each(stored: &[Row], holder: &Holder) {
    let picked = holder.many.iter();
    picked.map(|one| stored.iter().find(|row| row.key == one.key));
    holder.many.iter().map(|one| stored.iter().find(|row| row.key == one.key));
    let first = rows();
    first.filter(|first| stored.iter().all(|row| row.key == first.key));
    if let Some(list) = holder.many.first() {
        list.map(|one| stored.iter().find(|row| row.key == one.key));
    }
}
"#;

#[test]
fn a_callback_of_an_option_is_not_a_loop() {
    assert_eq!(
        lines(&RepeatedKeyedScan::default(), "src/a.rs", OPTIONAL),
        [14, 15, 17, 19]
    );
    let work = r#"
fn once(path: Option<&Path>, paths: &[PathBuf]) {
    path.and_then(|path| Some(path)).map(|path| {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        if path.is_absolute() { return None; }
        Some(text)
    });
    paths.iter().map(|path| {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        if !path.ends_with(".rs") { return None; }
        Some(text)
    });
}
"#;
    assert_eq!(lines(&WorkBeforeEarlyExit, "src/a.rs", work), [9]);
}

const RECORDED: &str = r#"
fn leave_with(errors: &[String]) -> ! { std::process::exit(1) }
fn in_a_loop(text: &str) {
    let names: Vec<String> = text.lines().filter(|line| !line.is_empty()).map(str::to_string).collect();
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    for name in &names {
        let Some(file) = parse(name) else {
            errors.push(format!("{name}: cannot parse"));
            continue;
        };
        sources.push(file);
    }
    if !errors.is_empty() {
        leave_with(&errors);
    }
    for (file, name) in sources.iter().zip(&names) {}
}
fn in_a_filter(names: &[String]) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let sources: Vec<File> = names.iter().filter_map(|name| match parse(name) {
        Ok(file) => Some(file),
        Err(problem) => {
            errors.push(problem);
            None
        }
    }).collect();
    let sizes: Vec<u32> = sizes();
    if !errors.is_empty() {
        return Err(errors);
    }
    for (file, size) in sources.iter().zip(&sizes) {}
    Ok(())
}
fn one_each(names: Vec<String>) {
    let mut sizes = Vec::with_capacity(names.len());
    for name in &names {
        for letter in name.chars() {
            if letter == ' ' { continue; }
        }
        sizes.push(name.len());
    }
    for (name, size) in names.iter().zip(&sizes) {}
}
fn made_as_long_as_the_list(names: &[String]) {
    let mut sizes = Vec::new();
    for name in names {
        if name.is_empty() { continue; }
        sizes.push(name.len());
    }
    sizes.resize_with(names.len(), Default::default);
    for (name, size) in names.iter().zip(&sizes) {}
}
fn in_another_order(names: &[String]) -> bool {
    let mut sorted = Vec::new();
    for name in names {
        if sorted.contains(name) { continue; }
        sorted.push(name.clone());
    }
    sorted.sort();
    names.iter().zip(&sorted).all(|(name, other)| name == other)
}
"#;

const LEFT_OUT: &str = r#"
fn in_silence(names: Vec<String>) {
    let mut sources = Vec::new();
    for name in &names {
        let Some(file) = parse(name) else { continue };
        sources.push(file);
    }
    for (file, name) in sources.iter().zip(&names) {}
}
fn recorded_but_goes_on(names: Vec<String>) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    for name in &names {
        let Some(file) = parse(name) else {
            errors.push(name);
            continue;
        };
        sources.push(file);
    }
    if !errors.is_empty() {
        warn(&errors);
    }
    for (file, name) in sources.iter().zip(&names) {}
}
fn one_way_is_silent(names: &[String]) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let sources: Vec<File> = names.iter().filter_map(|name| {
        if name.is_empty() { return None; }
        if name.len() > 9 { errors.push(name); return None; }
        Some(parse(name))
    }).collect();
    let sizes: Vec<u32> = sizes();
    if !errors.is_empty() {
        return Err(errors);
    }
    for (file, size) in sources.iter().zip(&sizes) {}
    Ok(())
}
"#;

#[test]
fn an_element_that_is_left_out_is_fine_when_the_function_ends_for_it() {
    let found = lines(&FilteredPositionalPairing, "src/a.rs", RECORDED);
    assert!(found.is_empty(), "{found:?}");
    assert_eq!(lines(&FilteredPositionalPairing, "src/a.rs", LEFT_OUT), [8, 23, 36]);
}

const BRANCHES: &str = r#"
fn one_branch(names: &[String]) {
    let mut sources = Vec::new();
    for name in names {
        if let Some(file) = parse(name) { sources.push(file); }
    }
    for (file, name) in sources.iter().zip(names) {}
}
fn the_other_arm_goes_on(names: &[String]) {
    let mut sources = Vec::new();
    for name in names {
        match parse(name) {
            Ok(file) => sources.push(file),
            Err(problem) => warn(problem),
        }
    }
    for (file, name) in sources.iter().zip(names) {}
}
fn the_else_goes_on(names: &[String]) {
    let mut sources = Vec::new();
    for name in names {
        if name.is_empty() { warn(name); } else { sources.push(parse(name)); }
    }
    for (file, name) in sources.iter().zip(names) {}
}
fn the_other_arm_is_recorded(text: &str) -> Result<(), Vec<String>> {
    let names: Vec<String> = text.lines().filter(|line| !line.is_empty()).map(str::to_string).collect();
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    for name in &names {
        match parse(name) {
            Ok(file) => sources.push(file),
            Err(problem) => errors.push(problem),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    for (file, name) in sources.iter().zip(&names) {}
    Ok(())
}
fn the_else_ends(names: &[String]) {
    let mut sources = Vec::new();
    for name in names {
        if let Some(file) = parse(name) { sources.push(file); } else { return; }
    }
    for (file, name) in sources.iter().zip(names) {}
}
fn the_else_is_recorded(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    for name in names {
        if let Some(file) = parse(name) { sources.push(file); } else { errors.push(name); }
    }
    if !errors.is_empty() { panic!("{errors:?}"); }
    for (file, name) in sources.iter().zip(names) {}
}
fn more_than_one_each(names: &[String]) {
    let mut letters = Vec::new();
    for name in names {
        for letter in name.chars() { if letter != ' ' { letters.push(letter); } }
    }
    for (letter, name) in letters.iter().zip(names) {}
}
"#;

#[test]
fn a_push_in_one_branch_leaves_an_element_out_unless_the_others_end_the_function() {
    assert_eq!(lines(&FilteredPositionalPairing, "src/a.rs", BRANCHES), [7, 17, 24]);
}

const CHECKED: &str = r#"
fn same_length(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { continue; } sources.push(parse(name)); }
    if sources.len() != names.len() { return; }
    for (file, name) in sources.iter().zip(names) {}
}
fn not_shorter(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { continue; } sources.push(parse(name)); }
    if sources.len() < names.len() { return; }
    for (file, name) in sources.iter().zip(names) {}
}
fn not_shorter_turned(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { continue; } sources.push(parse(name)); }
    if names.len() > sources.len() { return; }
    for (file, name) in sources.iter().zip(names) {}
}
fn asserted(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { continue; } sources.push(parse(name)); }
    assert_eq!(sources.len(), names.len(), "a, b");
    for (file, name) in sources.iter().zip(names) {}
}
fn asserted_condition(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { continue; } sources.push(parse(name)); }
    assert!(sources.len() == names.len());
    for (file, name) in sources.iter().zip(names) {}
}
fn else_leaves(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { continue; } sources.push(parse(name)); }
    if sources.len() == names.len() { log(); } else { return; }
    for (file, name) in sources.iter().zip(names) {}
}
fn around(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { continue; } sources.push(parse(name)); }
    
    if sources.len() == names.len() { for (file, name) in sources.iter().zip(names) {} }
}
fn around_else(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { continue; } sources.push(parse(name)); }
    
    if sources.len() != names.len() { log(); } else { for (file, name) in sources.iter().zip(names) {} }
}
fn no_errors_around(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { errors.push(name); continue; } sources.push(parse(name)); }
    
    if errors.is_empty() && ready() { for (file, name) in sources.iter().zip(names) {} }
}
fn no_errors_after(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { errors.push(name); continue; } sources.push(parse(name)); }
    if errors.len() > 0 || late() { return; }
    for (file, name) in sources.iter().zip(names) {}
}
fn not_raised(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { ok = false; continue; } sources.push(parse(name)); }
    if !ok { return; }
    for (file, name) in sources.iter().zip(names) {}
}
fn not_raised_around(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { ok = false; continue; } sources.push(parse(name)); }
    
    if ok { for (file, name) in sources.iter().zip(names) {} }
}
fn next_group(groups: &[Vec<String>]) {
    'group: for names in groups {
        let mut sources = Vec::new();
        for name in names {
            if name.is_empty() { continue 'group; }
            sources.push(parse(name));
        }
        for (file, name) in sources.iter().zip(names) {}
    }
}
fn stops(names: &[String]) {
    let mut sources = Vec::new();
    for name in names {
        if let Some(file) = parse(name) { sources.push(file); } else { break; }
    }
    for (file, name) in sources.iter().zip(names) {}
}
"#;

const UNCHECKED: &str = r#"
fn longer(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { continue; } sources.push(parse(name)); }
    
    if sources.len() > names.len() { for (file, name) in sources.iter().zip(names) {} }
}
fn other_length(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { continue; } sources.push(parse(name)); }
    
    if sources.len() != names.len() { for (file, name) in sources.iter().zip(names) {} }
}
fn either(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { continue; } sources.push(parse(name)); }
    
    if sources.len() == names.len() || ready() { for (file, name) in sources.iter().zip(names) {} }
}
fn cleared(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { errors.push(name); continue; } sources.push(parse(name)); }
    errors.clear();
    if !errors.is_empty() { return; }
    for (file, name) in sources.iter().zip(names) {}
}
fn raised_unread(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { ok = false; continue; } sources.push(parse(name)); }
    
    for (file, name) in sources.iter().zip(names) {}
}
fn set_back(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { ok = false; continue; } sources.push(parse(name)); }
    ok = true;
    if !ok { return; }
    for (file, name) in sources.iter().zip(names) {}
}
fn raised_around(names: &[String]) {
    let mut sources = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    for name in names { if name.is_empty() { ok = false; continue; } sources.push(parse(name)); }
    
    if !ok { for (file, name) in sources.iter().zip(names) {} }
}
fn from_inside(names: &[String]) {
    let mut sources = Vec::new();
    'name: for name in names {
        for letter in name.chars() { if letter == ' ' { continue 'name; } }
        sources.push(parse(name));
    }
    for (file, name) in sources.iter().zip(names) {}
}
"#;

#[test]
fn a_check_of_the_lengths_the_errors_or_a_flag_says_that_nothing_was_left_out() {
    let found = lines(&FilteredPositionalPairing, "src/a.rs", CHECKED);
    assert!(found.is_empty(), "{found:?}");
    assert_eq!(
        lines(&FilteredPositionalPairing, "src/a.rs", UNCHECKED),
        [8, 16, 24, 33, 41, 50, 58, 66]
    );
}
