#![allow(dead_code, reason = "each test target uses only some of these helpers")]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const COMMAND: &str = "work-outlives-timeout";
const SCRIPTS: [&str; 4] = ["ts", "tsx", "js", "mjs"];
const MARK: &str = "//~ ";
const COMMON: [(&str, &str); 5] = [
    (
        "src/timeout.ts",
        "export async function withTimeout<T>(work: Promise<T>, ms: number): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const limit = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(`timed out after ${ms} ms`)), ms);
  });
  try {
    return await Promise.race([work, limit]);
  } finally {
    clearTimeout(timer);
  }
}
",
    ),
    (
        "src/db.ts",
        "import { Pool } from 'pg';
export const pool = new Pool({ connectionString: process.env.DATABASE_URL });
",
    ),
    (
        "src/prisma.ts",
        "import { PrismaClient } from '@prisma/client';
export const prisma = new PrismaClient();
",
    ),
    (
        "src/orders.ts",
        "import { prisma } from './prisma';
export async function placeOrder(cart: { item: string }) {
  const item = await prisma.item.findUniqueOrThrow({ where: { id: cart.item } });
  const order = await prisma.order.create({ data: { item: item.id, total: item.price } });
  await prisma.payment.create({ data: { order: order.id, amount: item.price } });
  return order;
}
",
    ),
    (
        "src/summaries.ts",
        "import OpenAI from 'openai';
const openai = new OpenAI();
export async function summarize(parts: string[]) {
  let text = '';
  for (const part of parts) {
    const answer = await openai.responses.create({ model: 'small', input: text + part });
    text = answer.output_text;
  }
  return text;
}
",
    ),
];
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// The files of a case, and each `file:line harm subject` that it marks as reported.
#[derive(Default)]
struct Case {
    files: Vec<(String, String)>,
    expected: Vec<String>,
}

impl Case {
    fn add(&mut self, line: &str) {
        if let Some(file) = line.strip_prefix("--- ") {
            return self.files.push((file.to_string(), String::new()));
        }
        let (file, text) = self.files.last_mut().expect("a case starts with a file");
        let (code, marked) = line.split_once(MARK).unwrap_or((line, ""));
        text.push_str(code.trim_end());
        text.push('\n');
        if !marked.is_empty() {
            self.expected
                .push(format!("{file}:{} {}", text.lines().count(), marked.trim()));
        }
    }
}

/// The case named `wanted` of a case file: `=== <name>` starts a case and `--- <path>` a file of it. `//~ harm subject`
/// at the end of a line says that the line is reported for that harm and that work; the engine never sees the mark.
/// Every case also holds the files of `COMMON` that it does not bring itself.
fn read(cases: &str, wanted: &str) -> Case {
    let mut case = Case::default();
    let of_case = cases
        .lines()
        .skip_while(|line| line.strip_prefix("=== ") != Some(wanted))
        .skip(1);
    of_case
        .take_while(|line| !line.starts_with("=== "))
        .for_each(|line| case.add(line));
    assert!(!case.files.is_empty(), "no case `{wanted}`");
    for (file, text) in COMMON {
        if case.files.iter().all(|(own, _)| own != file) {
            case.files.push((file.to_string(), text.to_string()));
        }
    }
    case
}

fn is_script(file: &str) -> bool {
    Path::new(file)
        .extension()
        .and_then(|ending| ending.to_str())
        .is_some_and(|ending| SCRIPTS.contains(&ending))
}

fn answered(files: &[(String, String)]) -> Value {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let root: PathBuf = std::env::temp_dir().join(format!("np-{COMMAND}-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let listed: Vec<&str> = files
        .iter()
        .map(|(file, _)| file.as_str())
        .filter(|file| is_script(file))
        .collect();
    std::fs::write(root.join("files.txt"), listed.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([COMMAND, "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let output = std::fs::read_to_string(root.join("out.json")).expect("output");
    let _ = std::fs::remove_dir_all(&root);
    serde_json::from_str(&output).expect("json")
}

/// The findings of a case.
pub fn findings(cases: &str, name: &str) -> Vec<Value> {
    let output = answered(&read(cases, name).files);
    assert_eq!(output["handBacks"], serde_json::json!([]), "{name}");
    output["findings"].as_array().expect("findings").clone()
}

fn place(finding: &Value) -> String {
    let text = |value: &Value| value.as_str().expect("text").to_string();
    let data = &finding["data"];
    format!(
        "{}:{} {} {}",
        text(&finding["file"]),
        finding["line"],
        text(&data["harm"]),
        text(&data["subject"])
    )
}

/// Reports exactly the marked lines, each once.
pub fn assert_case(cases: &str, name: &str) {
    let mut expected = read(cases, name).expected;
    let mut found: Vec<String> = findings(cases, name).iter().map(place).collect();
    expected.sort();
    found.sort();
    assert_eq!(found, expected, "{name}: found, then expected");
}

/// Every case of a file has a test.
pub fn assert_all_tested(cases: &str, tested: &[&str]) {
    let mut named: Vec<&str> = cases.lines().filter_map(|line| line.strip_prefix("=== ")).collect();
    let mut tested = tested.to_vec();
    named.sort_unstable();
    tested.sort_unstable();
    assert_eq!(named, tested);
}
