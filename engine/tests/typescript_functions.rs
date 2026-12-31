//! What `typescript-functions` hands back of the functions it reads: its report, and those Node judges alone.
use serde_json::{Value, json};
use std::process::Command;

fn answer(name: &str, files: &[(&str, &str)]) -> Vec<Value> {
    let root = std::env::temp_dir().join(format!("nitpicker-functions-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    let mut lines = Vec::new();
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
        std::fs::write(&path, text).expect("file");
        lines.push(json!(file).to_string());
    }
    let (input, out) = (root.join("in.jsonl"), root.join("out.jsonl"));
    std::fs::write(&input, lines.join("\n")).expect("input");
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-functions", "--project", &root.display().to_string()])
        .args(["--in", &input.display().to_string()])
        .args(["--out", &out.display().to_string()])
        .output()
        .expect("engine");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let text = std::fs::read_to_string(&out).expect("output");
    std::fs::remove_dir_all(&root).expect("remove");
    text.lines()
        .map(|line| serde_json::from_str(line).expect("json"))
        .collect()
}

fn names(lines: &[Value]) -> Vec<&str> {
    lines.iter().filter_map(|line| line["unit"]["name"].as_str()).collect()
}

fn sum(name: &str, rate: &str) -> String {
    format!(
        "export function {name}(rows: number[], floor: number) {{\n  let sum = 0;\n  for (const row of rows) {{\n    \
         if (row > floor) {{\n      sum += row * {rate}(row) - floor;\n    }}\n  }}\n  return sum / rows.length;\n}}\n"
    )
}

/// Two files that import one function under other names and paths are copies, and a lone half of a surrogate pair in a
/// file changes nothing about that.
#[test]
fn an_imported_name_stands_for_the_module_it_leads_to() {
    let (total, summed, taxed) = (sum("total", "rate"), sum("summed", "price"), sum("taxed", "rate"));
    let files = [
        ("a.ts", &*format!("import {{ rate }} from './lib/rates';\n{total}")),
        (
            "lib/b.ts",
            &*format!("import {{ rate as price }} from './rates.js';\n{summed}"),
        ),
        (
            "c.ts",
            &*format!("import {{ rate }} from 'taxes';\nexport const half = '\\uD800';\n{taxed}"),
        ),
        ("lib/rates.ts", "export const rate = (a: number) => a;\n"),
    ];
    let lines = answer("names", &files);
    assert_eq!(names(&lines), Vec::<&str>::new());
    let found: Vec<&str> = lines
        .iter()
        .filter_map(|line| line["report"]["values"]["name"].as_str())
        .collect();
    assert_eq!(found.len(), 1, "{lines:?}");
    let other = lines[0]["report"]["values"]["other"].as_str().expect("the other copy");
    assert!(other.starts_with("summed") || other.starts_with("total"), "{other}");
}

#[test]
fn functions_that_node_judges_alone_are_kept_without_a_tree() {
    let text = "export function found(a: string) {\n  return a.indexOf('x') > 0;\n}\n\
                export function same(a: boolean) {\n  return a ? 1 : 1;\n}\n\
                export function differs(a: boolean) {\n  return a ? 1 : 2;\n}\n";
    let lines = answer("alone", &[("a.ts", text)]);
    assert_eq!(names(&lines), ["found", "same"]);
}
