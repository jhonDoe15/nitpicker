use serde_json::Value;
use std::process::Command;

const PAIRS: &[(&str, &str, &str)] = &[
    ("range operator", "for i in 0..n { t(i); }", "for i in 0..=n { t(i); }"),
    ("missing side", "t(..n)", "t(n..)"),
    ("range pattern", "if let 0..5 = n {}", "if let 0..=5 = n {}"),
    ("wildcard place", "let (a, _) = n; t(a)", "let (_, a) = n; t(a)"),
    ("wildcard in closure", "t(|a, _| a)", "t(|_, a| a)"),
    ("break value", "loop { break 1; }", "loop { break 2; }"),
    ("break of a name", "loop { break n; }", "loop { break; }"),
    ("move", "t(move || n)", "t(|| n)"),
    ("async closure", "t(async || n)", "t(|| n)"),
    ("closure return type", "t(|| -> u8 { 1 })", "t(|| -> u16 { 1 })"),
    ("loop label", "'a: loop { t(n); }", "loop { t(n); }"),
    ("while label", "'a: while t(n) {}", "'b: while t(n) {}"),
    ("for label", "'a: for i in n {}", "for i in n {}"),
    (
        "let else",
        "let Some(a) = n else { return }; t(a)",
        "let Some(a) = n else { panic!() }; t(a)",
    ),
    ("array repeat", "t([n; 4])", "t([n, 4])"),
    ("raw borrow", "t(&raw const n)", "t(&raw mut n)"),
    ("raw and plain borrow", "t(&raw mut n)", "t(&mut n)"),
    ("ref field", "let P { ref a } = n; t(a)", "let P { a } = n; t(a)"),
    ("comment after return", "return /* a */ 1;", "return /* a */ 2;"),
    (
        "comment after else",
        "if n {} else /* a */ { t(1) }",
        "if n {} else /* a */ { t(2) }",
    ),
];

fn comparable(tree: &mut Value) {
    let Some(node) = tree.as_object_mut() else { return };
    node.retain(|key, _| !matches!(key.as_str(), "start" | "end" | "text"));
    node.get_mut("children")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .for_each(comparable);
}

fn engine(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(args)
        .output()
        .expect("engine");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("utf8")
}

#[test]
fn different_syntax_gives_different_trees_the_search_reads() {
    let root = std::env::temp_dir().join(format!("nitpicker-rust-trees-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    let functions: Vec<String> = PAIRS
        .iter()
        .enumerate()
        .flat_map(|(at, (_, left, right))| {
            [
                format!("fn l{at}(n: N) {{ {left} }}"),
                format!("fn r{at}(n: N) {{ {right} }}"),
            ]
        })
        .collect();
    std::fs::write(root.join("pairs.rs"), functions.join("\n")).expect("file");
    let line: Value = serde_json::from_str(engine(&["rust-reuse", &root.display().to_string()]).trim()).expect("line");
    let trees: Vec<Value> = line["nearDuplicateUnits"]
        .as_array()
        .expect("units")
        .iter()
        .map(|unit| unit["tree"].clone())
        .collect();
    assert_eq!(trees.len(), PAIRS.len() * 2);
    let same: Vec<&str> = PAIRS
        .iter()
        .zip(trees.chunks(2))
        .filter(|(_, pair)| {
            let mut pair = pair.to_vec();
            pair.iter_mut().for_each(comparable);
            pair[0] == pair[1]
        })
        .map(|((name, _, _), _)| *name)
        .collect();
    assert_eq!(same, Vec::<&str>::new());
    let header = serde_json::json!({ "lists": [(0..trees.len()).map(|at| [at]).collect::<Vec<_>>()] });
    let lines: Vec<String> = std::iter::once(header.to_string())
        .chain(trees.iter().map(Value::to_string))
        .collect();
    let (input, output) = (root.join("trees.jsonl"), root.join("pairs.jsonl"));
    std::fs::write(&input, lines.join("\n") + "\n").expect("write");
    engine(&[
        "near-duplicate-search",
        "--in",
        &input.display().to_string(),
        "--out",
        &output.display().to_string(),
    ]);
    let _ = std::fs::remove_dir_all(&root);
}
