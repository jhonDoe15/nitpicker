//! What `typescript-functions` hands back of the functions it reads: those in a pair, and those Node judges alone.
use serde_json::{Value, json};
use std::process::Command;

fn answer(name: &str, files: &[(&str, &str, Value)], units: &[Value]) -> Vec<Value> {
    let root = std::env::temp_dir().join(format!("nitpicker-functions-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    let mut lines: Vec<String> = units.iter().map(|unit| json!({ "unit": unit }).to_string()).collect();
    for (file, text, names) in files {
        let path = root.join(file);
        std::fs::write(&path, text).expect("file");
        lines.push(json!({ "path": path, "display": file, "names": names }).to_string());
    }
    let (input, out) = (root.join("in.jsonl"), root.join("out.jsonl"));
    std::fs::write(&input, lines.join("\n")).expect("input");
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-functions", "--in", &input.display().to_string()])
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

#[test]
fn an_imported_name_is_the_value_the_caller_gives_it() {
    let files = [
        ("a.ts", &*sum("total", "rate"), json!({ "rate": "rates#rate" })),
        ("b.ts", &*sum("summed", "price"), json!({ "price": "rates#rate" })),
        ("c.ts", &*sum("taxed", "rate"), json!({ "rate": "taxes#rate" })),
        ("d.ts", "export const plain = (a: number) => a;\n", json!({})),
    ];
    let lines = answer("names", &files, &[]);
    let found = names(&lines);
    assert_eq!(found, ["total", "summed", "taxed"]);
    let value_of = |name: &str| {
        let line = lines.iter().find(|line| line["unit"]["name"] == name);
        let text = line.expect("kept").to_string();
        ["rates#rate", "taxes#rate"]
            .into_iter()
            .find(|value| text.contains(value))
    };
    assert_eq!(value_of("total"), Some("rates#rate"));
    assert_eq!(value_of("summed"), Some("rates#rate"));
    assert_eq!(value_of("taxed"), Some("taxes#rate"));
    assert_eq!(
        lines[lines.len() - 2..],
        [
            json!({ "members": [0, 1, 2], "pairs": [[0, 1], [0, 2], [1, 2]] }),
            json!({ "members": [0, 1, 2], "pairs": [] })
        ]
    );
}

#[test]
fn a_function_the_caller_read_is_compared_with_those_of_a_file() {
    let first = answer(
        "first",
        &[
            ("a.ts", &sum("total", "rate"), json!({})),
            ("b.ts", &sum("copy", "rate"), json!({})),
        ],
        &[],
    );
    let unit = first[0]["unit"].clone();
    let lines = answer("given", &[("b.ts", &sum("summed", "rate"), json!({}))], &[unit.clone()]);
    assert_eq!(names(&lines), ["total", "summed"]);
    assert_eq!(lines[0]["unit"], unit);
}

#[test]
fn functions_that_node_judges_alone_are_kept_without_a_tree() {
    let text = "export function found(a: string) {\n  return a.indexOf('x') > 0;\n}\n\
                export function same(a: boolean) {\n  return a ? 1 : 1;\n}\n\
                export function differs(a: boolean) {\n  return a ? 1 : 2;\n}\n";
    let lines = answer("alone", &[("a.ts", text, json!({}))], &[]);
    assert_eq!(names(&lines), ["found", "same"]);
    assert!(lines.iter().all(|line| line["tree"].is_null()), "{lines:?}");
}
