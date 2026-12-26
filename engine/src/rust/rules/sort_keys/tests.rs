use super::{AllocatingSortKey, PAIRS};
use crate::rust::rules::{lines, messages};

const TYPES: &str =
    "struct Row { name: String, path: PathBuf, tags: Vec<String>, rank: u32, shared: Arc<str>, at: Instant }\n";

fn is_reported(statement: &str) -> bool {
    let text = format!("{TYPES}fn f(mut rows: Vec<Row>, mut names: Vec<String>) {{ {statement} }}");
    !lines(&AllocatingSortKey, "src/a.rs", &text).is_empty()
}

fn wrong(statements: &[&'static str], expected: bool) -> Vec<&'static str> {
    statements
        .iter()
        .copied()
        .filter(|statement| is_reported(statement) != expected)
        .collect()
}

#[test]
fn a_key_built_on_the_heap_is_reported() {
    let reported = [
        "names.sort_by_key(|name| name.to_lowercase());",
        "names.sort_unstable_by_key(|name| name.to_uppercase());",
        "rows.sort_by_key(|row| row.name.clone());",
        "rows.sort_by_key(|row| row.path.clone());",
        "rows.sort_by_key(|row| row.tags.clone());",
        "rows.sort_by_key(|row| row.name.to_owned());",
        "rows.sort_by_key(|row| row.name.to_ascii_lowercase());",
        "rows.sort_by_key(|row| (row.rank, row.name.clone()));",
        "rows.sort_by_key(|row| std::cmp::Reverse(row.name.clone()));",
        "rows.sort_by_key(|row| format!(\"{}-{}\", row.rank, row.name));",
        "rows.sort_by_key(|row| row.rank.to_string());",
        "rows.sort_by_key(|row| row.path.to_string_lossy().into_owned());",
        "rows.sort_by_key(|row| row.tags.join(\",\"));",
        "rows.sort_by_key(|row| row.name.replace('-', \"_\"));",
        "rows.sort_by_key(|Row { name, .. }| name.to_lowercase());",
        "rows.sort_by_key(|row| { let name = row.name.trim(); name.to_lowercase() });",
        "rows[1..].sort_by_key(|row| row.name.clone());",
        "rows.sort_by_key(|row| format!(\"{}{}\", row.name.trim(), row.tags.len()));",
        "rows.sort_by_key(|row| vec![row.rank]);",
        "rows.sort_by_key(|row| row.name.trim_start().to_owned());",
        "rows.sort_by_key(|row| row.name.chars().rev().collect::<String>());",
        "rows.sort_by_key(|row| row.tags.iter().map(String::as_str).collect::<Vec<_>>());",
        "rows.sort_by_key(|row| (row.name.clone(), row.name.split('.').next().map(str::to_lowercase)));",
        "names.sort_by_key(|name| name.to_lowercase().len());",
        "names.sort_by_key(|name| name.replace(SEPARATOR, \"\"));",
        "names.sort_by_key(|name| name.to_lowercase())",
        "names.sort_by_key(|name: &String| name.to_lowercase());",
        "for list in lists { list.sort_by_key(|name| name.to_lowercase()) }",
    ];
    assert_eq!(wrong(&reported, true), Vec::<&str>::new());
}

#[test]
fn a_cheap_key_or_one_that_is_not_understood_is_not() {
    let silent = [
        "rows.sort_by_key(|row| row.rank);",
        "rows.sort_by_key(|row| row.shared.clone());",
        "rows.sort_by_key(|row| row.rank.clone());",
        "rows.sort_by_key(|row| row.unknown.clone());",
        "rows.sort_by_key(|row| row.clone());",
        "names.sort_by_key(|name| name.to_owned());",
        "names.sort_by_key(|name| name.len());",
        "rows.sort_by_key(|row| row.at.to_owned());",
        "letters.sort_by_key(|letter| letter.to_ascii_lowercase());",
        "names.sort_by_key(|name| name.chars().next().map(|first| first.to_lowercase().next()));",
        "names.sort_by_key(|name| name.chars().next().unwrap().to_lowercase().next());",
        "names.sort_by_cached_key(|name| name.to_lowercase());",
        "names.sort_by_key(key_of);",
        "names.sort_by_key(|name| key_of(name));",
        "names.sort_by_key(|name| { seen += 1; name.to_lowercase() });",
        "names.sort_by_key(|name| { println!(\"{name}\"); name.to_lowercase() });",
        "names.sort_by_key(|name| { log.push(name.clone()); name.to_lowercase() });",
        "names.sort_by_key(|name| ranks.position(name).to_string());",
        "for entry in WalkDir::new(root).sort_by_key(|entry| entry.file_name().to_string_lossy().to_string()) {}",
        "let walk = WalkDir::new(root).sort_by_key(|entry| entry.file_name().to_string_lossy().to_string());",
        "map.sort_by_key(|key, value| key.to_lowercase());",
        "map.sort_by_key(|key, _| key.to_lowercase());",
        "map.sort_by_key(|_, value| value.to_lowercase());",
        "names.iter().min_by_key(|name| name.to_lowercase());",
    ];
    assert_eq!(wrong(&silent, false), Vec::<&str>::new());
}

#[test]
fn a_key_that_may_have_an_effect_is_not() {
    let silent = [
        "rows.sort_by_key(|row| (cell.replace(1), row.name.clone()));",
        "rows.sort_by_key(|row| cell.take().to_string());",
        "rows.sort_by_key(|row| row.log.get(&row.name).to_string());",
        "rows.sort_by_key(|row| row.log.next().to_string());",
        "rows.sort_by_key(|row| (counter.next(), row.name.clone()));",
        "names.sort_by_key(|name| name.chars().map(record).collect::<String>());",
        "names.sort_by_key(|name| name.chars().map(Self::record).collect::<String>());",
        "names.sort_by_key(|name| name.chars().map(self.record).collect::<String>());",
        "names.sort_by_key(|name| name.trim_start_matches(f).to_lowercase());",
        "names.sort_by_key(|name| name.trim_start_matches(crate::is_seen).to_lowercase());",
        "rows.sort_by_key(|row| format!(\"{}{}\", cell.replace(1), row.name));",
        "rows.sort_by_key(|row| format!(\"{}{}\", row.name, next_id()));",
        "rows.sort_by_key(|row| format!(\"{}\", (row.rank, next_id())));",
        "rows.sort_by_key(|row| format!(\"{}\", { seen += 1; seen }));",
        "rows.sort_by_key(|row| format!(\"{}\", next!()));",
        "rows.sort_by_key(|row| vec![next_id()]);",
        "rows.sort_by_key(|row| vec![]);",
        "names.sort_by_key(|name| name.chars().collect::<ArrayString<8>>());",
        "let sorted = { list.sort_by_key(|name| name.to_lowercase()) };",
    ];
    assert_eq!(wrong(&silent, false), Vec::<&str>::new());
}

#[test]
fn a_field_name_with_two_types_is_not_understood() {
    let text = "struct A { name: String }\nstruct B { name: Arc<str> }\nfn f(mut all: Vec<A>) { all.sort_by_key(|a| a.name.clone()); }";
    assert_eq!(lines(&AllocatingSortKey, "src/a.rs", text), Vec::<usize>::new());
}

#[test]
fn test_code_is_left_alone() {
    let text =
        "#[cfg(test)]\nmod tests { fn f(mut names: Vec<String>) { names.sort_by_key(|name| name.to_lowercase()); } }";
    assert_eq!(lines(&AllocatingSortKey, "src/a.rs", text), Vec::<usize>::new());
    let plain = "fn f(mut names: Vec<String>) { names.sort_by_key(|name| name.to_lowercase()); }";
    assert_eq!(lines(&AllocatingSortKey, "tests/a.rs", plain), Vec::<usize>::new());
    assert_eq!(lines(&AllocatingSortKey, "src/a.rs", plain), [1]);
}

#[test]
fn the_message_names_the_list() {
    let found = messages(
        &AllocatingSortKey,
        "fn f() { self.names.sort_by_key(|name| name.to_lowercase()); }",
    );
    assert!(
        found[0].starts_with("Building the sort key of `self.names` allocates"),
        "{found:?}"
    );
}

/// Texts that are often equal once in lower case, with their place in the list, from a small generator.
fn generated(seed: u64) -> Vec<(String, usize)> {
    let mut state = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    let mut below = |limit: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % limit
    };
    let size = below(40) as usize;
    (0..size)
        .map(|at| (["a", "A", "b", "B", "ab", "Ab", ""][below(7) as usize].to_string(), at))
        .collect()
}

#[test]
fn both_forms_give_the_same_order_on_generated_lists() {
    assert_eq!(
        PAIRS.iter().map(|pair| pair.id.as_str()).collect::<Vec<_>>(),
        ["sort-by-built-key"]
    );
    for seed in 0..2000 {
        let (mut slow, mut fast, mut loose) = (generated(seed), generated(seed), generated(seed));
        slow.sort_by_key(|(text, _)| text.to_lowercase());
        fast.sort_by_cached_key(|(text, _)| text.to_lowercase());
        loose.sort_unstable_by_key(|(text, _)| text.to_lowercase());
        assert_eq!(slow, fast, "seed {seed}");
        let keys = |list: &[(String, usize)]| list.iter().map(|(text, _)| text.to_lowercase()).collect::<Vec<_>>();
        assert_eq!(keys(&loose), keys(&fast), "seed {seed}");
    }
}
