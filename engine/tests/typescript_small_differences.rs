//! Cases on which the engine once decided otherwise than the ESLint version of the rule (#6842), each checked without
//! types.
mod lint_rows;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const PAIRED: &str = "return blobs.map((x, i) => [x, sizes[i]]); }";

fn found(name: &str, (file, text): (&str, &str), rule: &str, setting: &str) -> Vec<Row> {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-small-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join(file), text).expect("source");
    let list = folder.join("list.tsv");
    std::fs::write(&list, format!("{}\tsrc/{file}\t{setting}", folder.join(file).display())).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", rule, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&folder);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    lint_rows::rows(&output.stdout)
}

#[test]
fn a_parameter_documented_as_a_boolean_is_a_flag_when_the_option_says_so() {
    let source = (
        "send.js",
        "/** @param {boolean} urgent */\nexport function send(urgent) { if (urgent) { run(); } }\n",
    );
    let count = |setting| {
        found(
            setting,
            source,
            "no-boolean-flag-parameter",
            &format!("no-boolean-flag-parameter.jsdoc={setting}"),
        )
        .len()
    };
    assert_eq!((count("true"), count("false")), (1, 0));
}

#[test]
fn a_private_method_is_not_a_route_registration() {
    let source = "import express from 'express';\nclass App { #post() {} run(app: App) { app.#post('/x', (req, res) => res.json(req.body)); } }\nconst app = express();\napp.use(express.json());\n";
    assert!(found("private", ("app.ts", source), "no-misplaced-middleware", "").is_empty());
}

#[test]
fn a_list_made_from_only_the_length_or_a_part_of_another_is_not_in_step_with_it() {
    let head = "export function f(entries: number[], names: number[]) { const blobs = entries.filter((x) => x > 0);";
    let count = |name: &str, sizes: &str| {
        let text = format!("{head} {sizes} {PAIRED}\n");
        found(name, ("pair.ts", &text), "no-filtered-positional-pairing", "").len()
    };
    assert_eq!(
        count(
            "length",
            "const count = blobs.map(String).length; const sizes = names.slice(count);"
        ),
        1
    );
    assert_eq!(
        count(
            "argument",
            "const skip = blobs.map(String); const sizes = load(names, skip);"
        ),
        1
    );
    assert_eq!(count("steps", "const sizes = Array.from(blobs.map(String));"), 0);
}

#[test]
fn an_import_named_by_a_string_is_followed() {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-small-named-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join("attempt.ts"), "export function attempt<T>(run: () => T): T | undefined { try { return run(); } catch { return undefined; } }\n").expect("source");
    let text = "import { 'attempt' as safely } from '../nitpicker-engine-small-named-PID/attempt';\nexport const load = (text: string) => safely(() => JSON.parse(text));\n";
    let text = text.replace("PID", &std::process::id().to_string());
    let rows = found("importer", ("load.ts", &text), "no-unguarded-json-parse", "");
    let _ = std::fs::remove_dir_all(&folder);
    assert!(rows.is_empty(), "{rows:?}");
}

#[test]
fn a_config_with_a_value_that_is_no_json_still_maps_its_paths() {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-small-config-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("app")).expect("folder");
    for (file, text) in [
        (
            "tsconfig.json",
            "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./*\"], \"x\": oops } } }",
        ),
        (
            "user.ts",
            "export async function loadUser(): Promise<string> { return 'a'; }\n",
        ),
        (
            "load.tsx",
            "import { use } from 'react';\nimport { loadUser } from '@/user';\nexport function View() { const user = use(loadUser()); return <p>{user}</p>; }\n",
        ),
    ] {
        std::fs::write(folder.join("app").join(file), text).expect("fixture");
    }
    let list = folder.join("list.tsv");
    std::fs::write(
        &list,
        format!("{}\tapp/load.tsx", folder.join("app/load.tsx").display()),
    )
    .expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", "react-no-uncached-use-promise", "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&folder);
    let rows: Vec<Row> = lint_rows::rows(&output.stdout);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0][1], "nitpicker/react-no-uncached-use-promise");
}
