//! The compiler config the checks write from the one of a project.
use super::super::config::Config;
use super::super::program::root_configs;
use super::{Case, PRIVATE, case};
use serde_json::{Value, json};

#[test]
fn the_configs_of_a_project_leave_out_those_that_running_checks_keep_there() {
    let case = case(
        "",
        &[
            ("package.json", PRIVATE),
            ("vite.config.ts", ""),
            (".nitpicker-diff-graph-1.config.mjs", ""),
            (".hidden.config.mjs", ""),
        ],
        &json!({}),
    );
    let found = root_configs(&case.path("package.json").replace("/package.json", "")).expect("the configs");
    assert_eq!(case.below(&found), [".hidden.config.mjs", "vite.config.ts"]);
}

fn with_config(options: &Value) -> Case {
    let config = json!({ "compilerOptions": options, "include": ["src"] }).to_string();
    let files = [
        ("package.json", PRIVATE),
        ("src/a.ts", "export {};\n"),
        ("tsconfig.json", config.as_str()),
    ];
    case("", &files, &json!({}))
}

fn read(case: &Case) -> Result<Config, String> {
    let workspace = vec![("lib".to_string(), vec!["/lib/index.ts".to_string()])];
    Config::read(
        &case.path("tsconfig.json"),
        Some("See the docs"),
        &case.places().root,
        workspace,
    )
}

/// The options written for a project with `options`, with the case's folder as `~`.
fn written(options: &Value) -> Value {
    let case = with_config(options);
    let config = read(&case).expect("a config");
    let text = config
        .text(&case.places().root, &config.files)
        .replace(&case.path(""), "~/");
    let written: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(written["files"], json!(["~/src/a.ts"]), "{options}");
    written["compilerOptions"].clone()
}

#[test]
fn a_config_keeps_its_own_options_and_says_what_the_checks_need() {
    assert_eq!(
        written(&json!({ "jsx": "preserve", "rootDir": "src", "paths": { "@app/*": ["app/*"] } })),
        json!({
            "noEmit": true, "allowJs": true, "checkJs": false, "skipLibCheck": true, "types": [],
            "typeRoots": written(&json!({}))["typeRoots"],
            "paths": { "lib": ["/lib/index.ts"], "@app/*": ["~/app/*"] },
        })
    );
    let plain = written(&json!({}));
    assert_eq!((&plain["jsx"], &plain["rootDir"]), (&json!("react-jsx"), &json!("/")));
}

#[test]
fn options_typescript_7_no_longer_has_are_said_in_those_it_has() {
    let cases = [
        (json!({ "target": "ES5" }), json!({ "target": "ES2015" })),
        (json!({ "esModuleInterop": false }), json!({ "esModuleInterop": null })),
        (
            json!({ "outFile": "out.js", "module": "amd" }),
            json!({ "outFile": null, "module": "preserve" }),
        ),
        (
            json!({ "moduleResolution": "nodenext" }),
            json!({ "module": "nodenext" }),
        ),
        (
            json!({ "moduleResolution": "node" }),
            json!({ "moduleResolution": null, "resolvePackageJsonExports": false, "resolvePackageJsonImports": false }),
        ),
        (
            json!({ "baseUrl": "src", "paths": { "@app/*": ["app/*"] } }),
            json!({ "baseUrl": null, "paths": { "lib": ["/lib/index.ts"], "@app/*": ["~/src/app/*"], "*": ["~/src/*"] } }),
        ),
    ];
    for (options, expected) in cases {
        let found = written(&options);
        for (name, value) in expected.as_object().expect("options") {
            assert_eq!(found.get(name), Some(value), "{name} of {options}");
        }
    }
}

#[test]
fn a_config_with_options_of_older_compilers_is_read_and_a_broken_one_refused() {
    for options in [
        json!({ "importsNotUsedAsValues": "error" }),
        json!({ "target": "es3", "module": "none" }),
    ] {
        written(&options);
    }
    let refused = read(&with_config(&json!({ "strickt": true })))
        .err()
        .expect("a problem");
    assert_eq!(
        refused,
        "The TypeScript config could not be read: Unknown compiler option 'strickt'. Did you mean 'strict'? See the docs"
    );
}

/// The compiler repeats the line of a file in every diagnostic about it.
#[test]
fn a_config_has_each_file_on_a_line_of_its_own() {
    let case = with_config(&json!({ "rootDir": "src" }));
    let config = read(&case).expect("a config");
    let text = config.text("/app", &["/app/a.ts".to_string(), "/lib/b.ts".to_string()]);
    let files: Vec<&str> = text
        .lines()
        .filter(|line| line.contains(".ts\""))
        .map(str::trim)
        .collect();
    assert!(files.contains(&"\"/app/a.ts\","), "{text}");
    assert!(files.contains(&"\"/lib/b.ts\""), "{text}");
}

#[test]
fn a_config_with_content_mappers_is_read_without_running_them() {
    let config = r#"{ "contentMappers": [{ "package": "mapper", "extensions": [".astro"] }], "include": ["src"] }"#;
    let mapper = r#"{ "name": "mapper", "version": "1.0.0", "typescript": { "contentMapper": "./run.js" } }"#;
    let files = [
        ("package.json", PRIVATE),
        ("src/a.ts", "export {};\n"),
        ("src/page.astro", "---\n---\n"),
        ("node_modules/mapper/package.json", mapper),
        (
            "node_modules/mapper/run.js",
            "require('node:fs').writeFileSync('ran', '');\n",
        ),
        ("tsconfig.json", config),
    ];
    let case = case("", &files, &json!({}));
    let config = read(&case).expect("a config");
    assert_eq!(config.files, [case.path("src/a.ts")]);
    assert!(!case.top.join("ran").exists());
}
