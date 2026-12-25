//! Custom TypeScript rules that ask for types (`type`, `subtypeOf`) run in the typed pass against a TypeScript 7
//! compiler, when one is installed; the other custom rules stay in the untyped pass. Without a compiler, only the
//! files a typed rule targets get a `!types` row.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const RULES: &str = "custom/promise-variable,custom/app-error,custom/plain-error,custom/text-variable,custom/unknown-value,custom/no-debugger";

fn compiler() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("NITPICKER_TYPESCRIPT_COMPILER") {
        return Some(PathBuf::from(named));
    }
    let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        ("macos", "x86_64") => "darwin-x64",
        ("macos", "aarch64") => "darwin-arm64",
        ("windows", "x86_64") => "win32-x64",
        ("windows", "aarch64") => "win32-arm64",
        _ => return None,
    };
    let name = if cfg!(windows) { "tsc.exe" } else { "tsc" };
    let installed = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../node_modules/@typescript/typescript-{platform}/lib/{name}"));
    installed.is_file().then_some(installed)
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/custom-rules/typed")
}

fn lint(compiler: Option<&Path>) -> Vec<String> {
    let list = std::env::temp_dir().join(format!(
        "custom-rules-typed-{}-{}.tsv",
        std::process::id(),
        compiler.is_some()
    ));
    std::fs::write(
        &list,
        "src/values.ts\tsrc/values.ts\nother/outside.ts\tother/outside.ts\n",
    )
    .expect("list");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .args([
            "typescript-lint",
            "--rules",
            RULES,
            "--custom-rules",
            "rules",
            "--files",
        ])
        .arg(&list);
    if let Some(compiler) = compiler {
        command
            .arg("--compiler")
            .arg(compiler)
            .args(["--project", "tsconfig.json"]);
    }
    let output = command.current_dir(root()).output().expect("engine");
    let _ = std::fs::remove_file(list);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    lint_rows::rows(&output.stdout)
        .into_iter()
        .map(|row| serde_json::Value::Array(row).to_string())
        .collect()
}

fn test_rules(compiler: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.arg("test-rules");
    if let Some(compiler) = compiler {
        command.arg("--compiler").arg(compiler);
    }
    command.arg("rules").current_dir(root()).output().expect("engine")
}

#[test]
fn typed_rules_match_through_the_compiler() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; typed custom rules not run");
        return;
    };
    let expected = [
        r#"["other/outside.ts","custom/no-debugger",2,3,"debugger",2,12]"#,
        r#"["src/values.ts","custom/text-variable",6,15,"text",6,30]"#,
        r#"["src/values.ts","custom/promise-variable",9,9,"pending holds a promise",9,16]"#,
        r#"["src/values.ts","custom/promise-variable",10,9,"later holds a promise",10,14]"#,
        r#"["src/values.ts","custom/app-error",12,9,"an application error",12,16]"#,
        r#"["src/values.ts","custom/plain-error",13,17,"a plain Error",13,28]"#,
        r#"["src/values.ts","custom/text-variable",14,9,"text",14,13]"#,
        r#"["src/values.ts","custom/app-error",15,9,"an application error",15,15]"#,
        r#"["src/values.ts","custom/text-variable",20,9,"text",20,26]"#,
        r#"["src/values.ts","custom/unknown-value",21,9,"unknown",21,24]"#,
    ];
    assert_eq!(lint(Some(&compiler)), expected);
}

#[test]
fn without_a_compiler_only_targeted_files_are_unread() {
    let expected = [
        r#"["other/outside.ts","custom/no-debugger",2,3,"debugger",2,12]"#,
        r#"["src/values.ts","!types",1,1,"the TypeScript 7 compiler did not open the project"]"#,
    ];
    assert_eq!(lint(None), expected);
}

#[test]
fn typed_examples_run_with_the_compiler_and_are_named_without_it() {
    let output = test_rules(None);
    assert_eq!(output.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(
            "warning: rules/app-error.yaml: app-error: the examples ask for types and did not run; give --compiler"
        ),
        "{stderr}"
    );
    assert!(stderr.ends_with("0 examples, 0 failed\n"), "{stderr}");
    let Some(compiler) = compiler() else { return };
    let output = test_rules(Some(&compiler));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}{stderr}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(stderr.ends_with("4 examples, 0 failed\n"), "{stderr}");
}
