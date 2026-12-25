use crate::rust::rules::loops::early_exit::WorkBeforeEarlyExit;
use crate::rust::rules::loops::keyed_scan::RepeatedKeyedScan;
use crate::rust::rules::loops::pairing::FilteredPositionalPairing;
use crate::rust::rules::lines;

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
    assert_eq!(lines(&RepeatedKeyedScan::default(), "src/a.rs", OPTIONAL), [14, 15, 17, 19]);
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
