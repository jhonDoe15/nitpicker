//! `@typescript-eslint/no-unused-private-class-members` on the engine against what the original rule reports for the
//! same files. The expected file comes from
//! `parity/typescript-class-members-expected.mts tests/fixtures/typescript-class-members <out>`.
mod lint_rows;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const RULE: &str = "@typescript-eslint/no-unused-private-class-members";

/// Members the original reports although something uses them or may use them.
const WRONG_IN_THE_ORIGINAL: [(&str, &str); 36] = [
    ("decides.ts", "closing"),
    ("decides.ts", "limit"),
    ("decides.ts", "opened"),
    ("decides.ts", "started"),
    ("marks.ts", "#brand"),
    ("marks.ts", "__kind"),
    ("marks.ts", "_nominal"),
    ("names.ts", "declared"),
    ("nested.ts", "byInner"),
    ("nested.ts", "viaCatch"),
    ("rendered.tsx", "Part"),
    ("this.ts", "computed"),
    ("this.ts", "fromSelf"),
    ("this.ts", "inExpression"),
    ("this.ts", "inField"),
    ("this.ts", "inFunction"),
    ("this.ts", "inMethodOfObject"),
    ("this.ts", "inOtherType"),
    ("this.ts", "inParameter"),
    ("this.ts", "quoted"),
    ("this.ts", "rested"),
    ("this.ts", "sharedByInstance"),
    ("this.ts", "viaCast"),
    ("this.ts", "viaMoved"),
    ("this.ts", "viaUntyped"),
    ("whole.tsx", "byCast"),
    ("whole.tsx", "byHeld"),
    ("whole.tsx", "either"),
    ("whole.tsx", "fixed"),
    ("whole.tsx", "keyed"),
    ("whole.tsx", "looped"),
    ("whole.tsx", "onOpen"),
    ("whole.tsx", "rendered"),
    ("whole.tsx", "spread"),
    ("whole.tsx", "taken"),
    ("whole.tsx", "typed"),
];

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn rows(files: &[PathBuf], name: &str) -> Vec<String> {
    let named = |file: &PathBuf| {
        format!(
            "{}\t{}\n",
            file.display(),
            file.file_name().expect("name").to_string_lossy()
        )
    };
    let list = std::env::temp_dir().join(format!("nitpicker-engine-members-{name}-{}.tsv", std::process::id()));
    std::fs::write(&list, files.iter().map(named).collect::<String>()).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULE, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let rows = lint_rows::rows(&output.stdout).into_iter();
    let mut found: Vec<String> = rows.map(|row| Value::Array(row).to_string()).collect();
    found.sort();
    found
}

fn rows_of(code: &str, name: &str) -> Vec<String> {
    let file = std::env::temp_dir().join(format!("nitpicker-engine-members-{name}-{}.ts", std::process::id()));
    std::fs::write(&file, code).expect("source");
    let found = rows(std::slice::from_ref(&file), name);
    let _ = std::fs::remove_file(&file);
    found
}

fn is_known_difference(row: &Value) -> bool {
    WRONG_IN_THE_ORIGINAL.iter().any(|(file, member)| {
        row[0] == *file
            && row[4]
                .as_str()
                .is_some_and(|message| message.contains(&format!("'{member}'")))
    })
}

#[test]
fn members_are_reported_as_the_original_reports_them_except_for_the_known_differences() {
    let fixtures = folder().join("fixtures").join("typescript-class-members");
    let files: Vec<PathBuf> = std::fs::read_dir(fixtures)
        .expect("fixtures")
        .map(|entry| entry.expect("entry").path())
        .collect();
    let written = std::fs::read_to_string(folder().join("expected").join("typescript-class-members.json"));
    let original: Vec<Value> = serde_json::from_str(&written.expect("rows")).expect("json");
    assert_eq!(
        original.iter().filter(|row| is_known_difference(row)).count(),
        WRONG_IN_THE_ORIGINAL.len()
    );
    let mut expected: Vec<String> = original
        .iter()
        .filter(|row| !is_known_difference(row))
        .map(Value::to_string)
        .collect();
    expected.sort();
    assert_eq!(rows(&files, "fixtures"), expected);
}

#[test]
fn long_chains_and_deep_nesting_are_answered_at_once() {
    let chain: String = (0..200).map(|at| format!("const p{} = p{at};\n", at + 1)).collect();
    let again = "if (flag) { held = held.next ?? held; }\n".repeat(40);
    let nested = (0..200).fold("this.used".to_string(), |inner, _| format!("(() => {inner})()"));
    let classes: String = (0..60)
        .map(|at| format!("class C{at} {{ private m = 1; run(o: any) {{ "))
        .collect();
    let code = format!(
        "class A {{ private used = 1; private idle = 1; run(flag: boolean) {{ \
         const p0 = this; {chain} let held: any = this; {again} \
         return [p200, held.idle, {nested}]; }} }}\n{classes} o.other; {}",
        "} }".repeat(60)
    );
    let started = Instant::now();
    let found = rows_of(&code, "chain");
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    assert_eq!(found.len(), 60, "{found:?}");
}
