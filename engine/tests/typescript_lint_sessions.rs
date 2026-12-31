//! Several lint sessions ask one program of the linked compiler, each with a checker of its own. Their findings are
//! those of a single session.
mod lint_rows;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

const FILES: usize = 300;
const SETTINGS: &str = concat!(
    "unread=1\n",
    r#"type-aware=[{"name":"no-floating-promises"},{"name":"await-thenable"},{"name":"no-unsafe-return"},"#,
    r#"{"name":"require-array-sort-compare"}]"#,
    "\n"
);
/// Asks for properties and signatures of instantiated types, which are made by the checker that is asked.
const SOURCE: &str = "
export function collect(rows: Map<string, number[]>, names: string[], sets: Set<string>[]): string {
  for (const values of rows.values()) {
    values.push(1);
  }
  const shown = names.map((name) => name.toUpperCase()).filter((name) => name.length > 0);
  shown.forEach((name) => sets[0]?.add(name));
  rows.forEach((values, key) => values.sort((left, right) => left - right).map((value) => `${key}:${value}`));
  rows.forEach((values) => values.sort());
  return Array.from(rows.keys()).map((key) => key).join(names.values().next().value);
}

export async function wait(entries: Promise<string[]>[]): Promise<void> {
  entries.map(async (entry) => (await entry).map((value) => value));
  Promise.all(entries).then((all) => all.flat().map((value) => value.trim()));
}
";

fn linked() -> Option<PathBuf> {
    if cfg!(not(all(target_os = "linux", target_arch = "x86_64"))) {
        return None;
    }
    let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../node_modules");
    Some(modules.join("@tsrs/linux-x64-gnu/tsrs")).filter(|file| file.is_file())
}

fn write(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
    std::fs::write(path, text).expect("file");
}

fn lint(root: &Path, compiler: &Path, sessions: usize) -> Vec<Vec<serde_json::Value>> {
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .current_dir(root)
        .args(["typescript-lint", "--typed-sessions", &sessions.to_string()])
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(root.join("tsconfig.json"))
        .args(["--files", "files.tsv", "--settings", "settings.txt"])
        .args(["--rules", "_TypeAware,no-parameter-mutation"])
        .output()
        .expect("engine runs");
    let told = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success() && !told.contains("panicked"), "{told}");
    lint_rows::rows(&output.stdout)
}

#[test]
fn several_sessions_on_one_program_find_what_one_session_finds() {
    let Some(compiler) = linked() else {
        return;
    };
    let root = std::env::temp_dir().join(format!("nitpicker-lint-sessions-{}", std::process::id()));
    let options = json!({
        "target": "es2022", "lib": ["es2023", "dom"], "module": "esnext", "moduleResolution": "bundler",
        "strict": true, "types": [], "noEmit": true,
    });
    let config = json!({ "compilerOptions": options, "include": ["src"] });
    write(&root, "tsconfig.json", &config.to_string());
    write(&root, "settings.txt", SETTINGS);
    let mut listed = String::new();
    for index in 0..FILES {
        let name = format!("src/file{index:03}.ts");
        let source = format!(
            "{SOURCE}{}",
            "export const own = [1].map((value) => value);\n".repeat(index % 3)
        );
        let renamed = source.replace("collect", &format!("collect{index}"));
        write(&root, &name, &renamed.replace("rows", &format!("rows{index}")));
        listed.push_str(&format!("{}\t{name}\t#1\n", root.join(&name).display()));
    }
    write(&root, "files.tsv", &listed);
    let alone = lint(&root, &compiler, 1);
    let told = serde_json::to_string(&alone).expect("rows");
    assert!(!told.contains("!types") && !told.contains("!parse"), "{told}");
    for rule in [
        "no-floating-promises",
        "require-array-sort-compare",
        "no-parameter-mutation",
    ] {
        assert!(told.contains(rule), "{rule}: {told}");
    }
    for _ in 0..3 {
        assert_eq!(lint(&root, &compiler, 4), alone);
    }
    std::fs::remove_dir_all(&root).expect("removed");
}
