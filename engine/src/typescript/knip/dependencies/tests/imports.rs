use super::{hand_back, issues, none};
use serde_json::json;

const PRIVATE: (&str, &str) = ("package.json", r#"{"name":"fixture","private":true,"main":"src/index.ts"}"#);

fn of_source(name: &str, source: &str) -> Vec<String> {
    issues(name, &none(), &[PRIVATE, ("src/index.ts", source)])
}

// The first import of a package in a file is the one knip reports, at its specifier; Node's modules, `virtual:`
// names, `node` and `bun` and the workspace's own name are never unlisted.
#[test]
fn a_package_no_list_names_is_unlisted_once_per_file() {
    let source = "import a from 'ghost/sub';\nimport 'ghost';\nimport 'node:fs';\nimport '_http_agent';\n\
import 'virtual:x';\nimport 'bun';\nimport 'fixture';\nexport * from '@scope/pkg/deep';\n";
    let wanted = ["src/index.ts unlisted ghost:1:15:14", "src/index.ts unlisted @scope/pkg:8:15:149"];
    assert_eq!(of_source("unlisted", source), wanted);
}

// knip skips every name that starts with `http` when it resolves to nothing, packages included.
#[test]
fn a_missing_name_that_starts_with_http_is_not_reported() {
    assert!(of_source("http", "import 'http-errors';\nimport 'https://x.y/z.js';\n").is_empty());
}

#[test]
fn loaders_queries_and_protocols_are_cut_from_a_name() {
    let source = "import '!!loader!./b';\nimport 'ghost?raw';\nimport '-dash';\nimport 'file:x';\n";
    let wanted = [
        "src/index.ts unlisted loader:1:8:7",
        "src/index.ts unlisted ghost:2:8:30",
        "src/index.ts unlisted dash:3:8:50",
        "src/index.ts unlisted file:4:8:66",
    ];
    assert_eq!(of_source("sanitized", source), wanted);
}

// A file that exists is resolved whatever it holds; styles, data and gitignored files are never unresolved, and a
// gitignored source counts under the extension it is written with.
#[test]
fn only_missing_script_files_are_unresolved() {
    let source = "import './nope';\nimport './nope.js';\nimport './nope.css';\nimport './nope.json';\n\
import './here.txt';\nimport '../gen/a';\nimport '../made.js';\n";
    let files = [PRIVATE, ("src/index.ts", source), ("src/here.txt", "x"), (".gitignore", "gen\n/made.ts\n")];
    let wanted = ["src/index.ts unresolved ./nope:1:8:7", "src/index.ts unresolved ./nope.js:2:8:24"];
    assert_eq!(issues("unresolved", &none(), &files), wanted);
    let config = json!({ "ignoreUnresolved": ["\\.js$"] });
    assert_eq!(issues("unresolved-ignored", &config, &files), wanted[..1]);
}

// A peer of a listed package is covered while it is installed (knip asks `isResolved`), an engine always.
#[test]
fn peers_of_listed_packages_and_engines_cover_a_name() {
    let manifest =
        r#"{"name":"fixture","private":true,"main":"src/index.ts","dependencies":{"ui":"1"},"engines":{"vscode":"1"}}"#;
    let ui = ("node_modules/ui/package.json", r#"{"main":"i.js","peerDependencies":{"react":"*","gone":"*"}}"#);
    let files = [
        ("package.json", manifest),
        ("src/index.ts", "import 'ui';\nimport 'react';\nimport 'gone';\nimport 'vscode';\n"),
        ui,
        ("node_modules/ui/i.js", ""),
        ("node_modules/react/package.json", r#"{"main":"i.js"}"#),
        ("node_modules/react/i.js", ""),
        ("node_modules/@types/react/index.d.ts", "export {};"),
    ];
    assert_eq!(issues("peers", &none(), &files), ["src/index.ts unlisted gone:3:8:36"]);
}

// `@types/x` covers `x` only where its types are all that is used, and `export { a }` of an imported type is a second
// import that is as type-only as the first.
#[test]
fn a_types_package_covers_type_imports_only() {
    let manifest = r#"{"private":true,"main":"src/index.ts","devDependencies":{"@types/x":"1","@types/s__y":"1"}}"#;
    let types = "import type { a } from 'x';\nexport { a };\n";
    let unused = ["package.json devDependencies @types/s__y"];
    assert_eq!(issues("types", &none(), &[("package.json", manifest), ("src/index.ts", types)]), unused);
    let value = "import type { a } from 'x';\nimport { b } from '@s/y';\nexport { a, b };\n";
    let wanted = ["src/index.ts unlisted @s/y:2:19:46"];
    assert_eq!(issues("types-value", &none(), &[("package.json", manifest), ("src/index.ts", value)]), wanted);
}

// A package installed under another name is named by where the import finds it.
#[test]
fn an_aliased_install_keeps_the_name_it_is_imported_by() {
    let manifest = r#"{"name":"fixture","private":true,"main":"src/index.ts","dependencies":{"alias":"npm:real@1"}}"#;
    let files = [
        ("package.json", manifest),
        ("src/index.ts", "import 'alias';\n"),
        ("node_modules/alias/package.json", r#"{"name":"real","main":"i.js"}"#),
        ("node_modules/alias/i.js", ""),
    ];
    assert!(issues("alias", &none(), &files).is_empty());
}

#[test]
fn a_template_require_is_a_require() {
    let source = "require(`ghost`);\n";
    let found = issues("template", &none(), &[PRIVATE, ("src/index.ts", source)]);
    assert_eq!(found, ["src/index.ts unlisted ghost:1:9:8"]);
}

#[test]
fn constructs_that_name_more_go_back() {
    let of = |name: &str, source: &str| hand_back(name, &none(), &[PRIVATE, ("src/index.ts", source)]);
    assert!(of("shell", "await $`tool run`;\n").starts_with("a script of a call"));
    assert!(of("through", "import '../node_modules/ghost/x';\n").starts_with("an import through node_modules"));
    assert!(of("comment", "const a = /** @type {import('ghost').X} */ (0);\n").starts_with("import type in a comment"));
    assert!(of("inherited", "import 'constructor';\n").contains("which every JavaScript object has"));
}

#[test]
fn a_path_mapping_that_finds_nothing_goes_back() {
    let tsconfig = r#"{"compilerOptions":{"paths":{"@/*":["./src/*"]}}}"#;
    let files = |source: &'static str| [PRIVATE, ("tsconfig.json", tsconfig), ("src/index.ts", source)];
    assert!(hand_back("mapped", &none(), &files("import '@/nope';\n")).contains("with tsconfig paths"));
    assert_eq!(issues("unmapped", &none(), &files("import 'ghost';\n")), ["src/index.ts unlisted ghost:1:8:7"]);
}

// knip maps names by the paths of the workspace's tsconfig in every file, one below another tsconfig too.
#[test]
fn a_name_only_the_outer_tsconfig_maps_goes_back() {
    let files = [
        PRIVATE,
        ("tsconfig.json", r#"{"compilerOptions":{"paths":{"@app/*":["./src/*"]}}}"#),
        ("src/index.ts", "import '../test/a';\n"),
        ("test/tsconfig.json", r#"{"compilerOptions":{}}"#),
        ("test/a.ts", "import '@app/x';\n"),
        ("src/x.ts", ""),
    ];
    assert!(hand_back("outer-paths", &none(), &files).contains("with tsconfig paths"));
}

// knip also tries a relative name in each of the `rootDirs`.
#[test]
fn a_missing_name_with_root_dirs_goes_back() {
    let tsconfig = ("tsconfig.json", r#"{"compilerOptions":{"rootDirs":["src","gen"]}}"#);
    let files = |source: &'static str| [PRIVATE, tsconfig, ("src/index.ts", source), ("gen/b.ts", "")];
    assert_eq!(hand_back("roots", &none(), &files("import './nope';\n")), "a tsconfig with rootDirs");
}

// knip parses a .js file without JSX, which leaves it only some of the imports.
#[test]
fn jsx_in_a_js_file_goes_back() {
    let manifest = r#"{"private":true,"main":"src/index.js"}"#;
    let of =
        |name: &str, source: &str| hand_back(name, &none(), &[("package.json", manifest), ("src/index.js", source)]);
    assert!(of("jsx", "const a = <div/>;\nimport 'ghost';\n").starts_with("not parsed"));
    assert!(of("fragment", "const a = <>x</>;\n").starts_with("not parsed"));
}

#[test]
fn a_listed_package_that_is_a_project_file_is_used() {
    let manifest = r#"{"name":"fixture","private":true,"main":"src/index.ts","dependencies":{"core":"1"}}"#;
    let tsconfig = r#"{"compilerOptions":{"paths":{"core":["./src/core.ts"]}}}"#;
    let files = [("package.json", manifest), ("tsconfig.json", tsconfig), ("src/index.ts", "import 'core';\n")];
    let files: Vec<_> = files.into_iter().chain([("src/core.ts", "")]).collect();
    assert!(issues("local", &none(), &files).is_empty());
}

#[test]
fn a_name_through_the_own_exports_map_goes_back() {
    let manifest = r#"{"name":"fixture","private":true,"main":"src/index.ts","exports":{".":"./src/index.ts"}}"#;
    let files = [("package.json", manifest), ("src/index.ts", "import 'fixture/nope';\n")];
    assert!(hand_back("own-map", &none(), &files).contains("through the package's own map"));
}

// The walk over the import graph follows no name with a query; knip follows it without one.
#[test]
fn an_import_of_a_file_the_walk_missed_goes_back() {
    let files = [PRIVATE, ("src/index.ts", "import './b?raw';\n"), ("src/b.ts", "import 'ghost';\n")];
    assert!(hand_back("query", &none(), &files).contains("names a file the walk did not reach"));
}
