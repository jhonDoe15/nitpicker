use super::facts::{Facts, of_test_text};
use super::*;

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("nitpicker-ambient-{name}-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&root));
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root.canonicalize().unwrap()
}

fn graph(root: &Path, files: &[&str], mapped: &[&str]) -> Graph {
    let named = files.iter().map(|file| slashed(&root.join(file))).collect();
    Graph::of(named, &mapped.iter().map(|name| name.to_string()).collect::<Vec<_>>())
}

fn needs<'g>(graph: &'g Graph, file: &str) -> Option<&'g Vec<Need>> {
    graph
        .needs
        .iter()
        .find(|(at, _)| graph.files[*at].ends_with(file))
        .map(|(_, needs)| needs)
}

fn package(names: &[&str]) -> Vec<Need> {
    vec![Need::Package(names.iter().map(|name| name.to_string()).collect())]
}

fn loaded(files: &[&str]) -> Loaded {
    Loaded::of(
        &files.iter().map(|file| file.to_string()).collect::<Vec<_>>(),
        &mut Homes::default(),
    )
}

#[test]
fn a_file_is_global_as_a_script_a_global_block_or_a_namespace_export() {
    for text in [
        "declare const x: number;",
        "declare global { var x: number }\nexport {};",
        "export as namespace X;\nexport const a: 1;",
        "export {};\nconst = ;",
    ] {
        assert!(of_test_text("/a.d.ts", text).global, "{text}");
    }
    for text in [
        "export const a: 1;",
        "import x = require('x');",
        "export = x;\ndeclare const x: 1;",
    ] {
        assert!(!of_test_text("/a.d.ts", text).global, "{text}");
    }
    assert!(of_test_text("/a.js", "var shared = 1;").global);
    assert!(of_test_text("/a.js", "module.exports = 1;").global);
    assert!(!of_test_text("/a.js", "export const a = 1;").global);
    assert!(facts::of("/nowhere/a.d.ts").global);
}

#[test]
fn a_module_block_augments_in_a_module_and_declares_in_a_script() {
    let augmenting = of_test_text("/a.d.ts", "declare module 'x' { interface A {} }\nexport {};");
    assert_eq!(
        augmenting,
        Facts {
            augments: vec!["x".into()],
            ..Facts::default()
        }
    );
    let declaring = of_test_text(
        "/a.d.ts",
        "declare module '*.svg' { const url: string; export default url }",
    );
    assert_eq!(
        declaring,
        Facts {
            global: true,
            declares: vec!["*.svg".into()],
            ..Facts::default()
        }
    );
}

#[test]
fn reads_the_libraries_and_type_packages_a_file_asks_for() {
    let facts = of_test_text(
        "/a.d.ts",
        "/* x */ /// <Reference LIB=\"DOM\" />\n/// <reference types='node' />\nexport {};",
    );
    assert_eq!(
        (facts.libs, facts.types, facts.global),
        (vec!["dom".to_string()], vec!["node".to_string()], false)
    );
}

#[test]
fn a_file_passes_on_what_it_exports_from_another_module_in_any_form() {
    for text in [
        "export * from 'y';",
        "export * as z from 'y';",
        "export { A } from 'y';",
        "export type { A as B } from 'y';",
        "import { A } from 'y';\nexport { A as B };",
        "import A from 'y';\nexport default A;",
        "import x = require('y');\nexport = x;",
        "import * as x from 'y';\nexport = x.Inner;",
        "import * as x from 'y';\nexport import A = x.Inner.A;",
        "import { A } from 'y';\ndeclare namespace n { export { A } }\nexport = n;",
    ] {
        assert_eq!(of_test_text("/a.d.ts", text).passes, ["y"], "{text}");
    }
    assert!(
        of_test_text(
            "/a.d.ts",
            "import { A } from 'y';\nexport interface B extends A { a: A }"
        )
        .passes
        .is_empty()
    );
    assert_eq!(
        of_test_text(
            "/a.js",
            "import 'x';\nimport { a } from 'y';\nmodule.exports = require('z');"
        )
        .passes,
        ["y", "z"]
    );
}

#[test]
fn reads_the_modules_and_files_that_one_loads() {
    let text = "/// <reference path=\"b.d.ts\" />\nimport './c';\nexport * from '../d';\nexport type E = import('.').E;\nconst f = () => import('g');";
    assert_eq!(
        of_test_text("/a.d.ts", text).loads,
        ["./b.d.ts", "./c", ".", "g", "../d"]
    );
}

#[test]
fn an_augmenting_file_needs_the_package_and_those_it_passes_on() {
    let root = folder(
        "stars",
        &[
            (
                "types/router.d.ts",
                "declare module 'router-dom' { interface A {} }\nexport {};",
            ),
            (
                "types/scoped.d.ts",
                "declare module '@s/core/sub' { interface A {} }\nexport {};",
            ),
            ("types/plain.d.ts", "export {};"),
            ("node_modules/router-dom/index.d.ts", "export * from 'router';"),
            ("node_modules/router/index.d.ts", "export interface A {}"),
            ("node_modules/@types/s__core/index.d.ts", "export interface A {}"),
        ],
    );
    let files = [
        "node_modules/router/index.d.ts",
        "node_modules/router-dom/index.d.ts",
        "types/router.d.ts",
        "types/scoped.d.ts",
        "types/plain.d.ts",
    ];
    let graph = graph(&root, &files, &[]);
    assert_eq!(graph.homes[1], Some("router-dom".to_string()));
    assert_eq!(
        needs(&graph, "types/router.d.ts"),
        Some(&package(&["router-dom", "router"]))
    );
    assert_eq!(needs(&graph, "types/scoped.d.ts"), Some(&package(&["@s/core"])));
    assert_eq!(needs(&graph, "types/plain.d.ts"), None);
}

#[test]
fn a_package_that_passes_on_what_nothing_places_is_always_needed() {
    let augmenting = "declare module 'outer' { interface A {} }\nexport {};";
    for (name, passing) in [
        ("private", "export * from '#inner';"),
        ("mapped", "export { A } from '@app/one';"),
        ("builtin", "export * from 'events';"),
    ] {
        let root = folder(
            &format!("unplaced-{name}"),
            &[
                ("types/a.d.ts", augmenting),
                ("node_modules/outer/index.d.ts", "export * from './own';"),
                ("node_modules/outer/own.d.ts", passing),
                ("node_modules/@app/one/index.d.ts", "export {};"),
            ],
        );
        let files = [
            "node_modules/outer/own.d.ts",
            "node_modules/outer/index.d.ts",
            "types/a.d.ts",
        ];
        assert_eq!(
            needs(&graph(&root, &files, &["@app/*"]), "types/a.d.ts"),
            Some(&vec![Need::Always]),
            "{name}"
        );
    }
}

#[test]
fn a_linked_workspace_package_is_known_by_its_manifest() {
    let root = folder(
        "linked",
        &[
            ("types/a.d.ts", "declare module 'alias' { interface A {} }\nexport {};"),
            ("packages/one/package.json", r#"{"name": "@w/one"}"#),
            ("packages/one/src/index.ts", "export interface A {}"),
            ("node_modules/keep/index.d.ts", ""),
        ],
    );
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("packages/one"), root.join("node_modules/alias")).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(root.join("packages/one"), root.join("node_modules/alias")).unwrap();
    let graph = graph(&root, &["types/a.d.ts"], &[]);
    let needed = needs(&graph, "types/a.d.ts").unwrap();
    assert!(loaded(&[&slashed(&root.join("packages/one/src/index.ts"))]).needs(&needed[0]));
    assert!(!loaded(&["/x/node_modules/other/index.d.ts"]).needs(&needed[0]));
}

#[test]
fn an_augmented_module_that_cannot_be_placed_is_always_needed() {
    let augmenting = |module: &str| format!("declare module '{module}' {{ interface A {{}} }}\nexport {{}};");
    let root = folder(
        "always",
        &[
            ("missing.d.ts", &augmenting("not-installed")),
            ("builtin.d.ts", &augmenting("events")),
            ("declared.d.ts", &augmenting("shape.svg")),
            ("mapped.d.ts", &augmenting("@app/one")),
            ("wild.d.ts", "declare module '*.svg' {}"),
            ("node_modules/events/index.d.ts", "export {};"),
            ("node_modules/@app/one/index.d.ts", "export {};"),
            ("node_modules/shape.svg/index.d.ts", "export {};"),
        ],
    );
    let files = [
        "missing.d.ts",
        "builtin.d.ts",
        "declared.d.ts",
        "mapped.d.ts",
        "wild.d.ts",
    ];
    let graph = graph(&root, &files, &["@app/*"]);
    for file in files {
        assert_eq!(needs(&graph, file), Some(&vec![Need::Always]), "{file}");
    }
}

#[test]
fn a_library_is_needed_while_the_program_lacks_it() {
    let program = loaded(&["bundled:///libs/lib.es2022.d.ts"]);
    assert!(program.needs(&Need::NoLibrary("dom".into())));
    assert!(!program.needs(&Need::NoLibrary("es2022".into())));
}

#[test]
fn the_graph_config_leaves_out_what_is_the_packages_own() {
    let ambient = Ambient {
        files: vec!["/r/types/a.d.ts".into()],
        ..Ambient::default()
    };
    let config = |options: Value| match json!({ "extends": "../../tsconfig.json", "compilerOptions": options, "include": ["src"] })
    {
        Value::Object(config) => config,
        _ => unreachable!(),
    };
    let written = graph_config(
        &config(json!({ "strict": true, "paths": { "a": ["./src"] } })),
        Path::new("/r/packages/a"),
        &ambient,
    );
    let expected = json!({
        "extends": "/r/tsconfig.json", "compilerOptions": { "strict": true, "types": [] }, "include": [], "files": ["/r/types/a.d.ts"],
    });
    assert_eq!(written, Some(expected));
    assert_eq!(
        graph_config(
            &config(json!({ "typeRoots": ["./types"] })),
            Path::new("/r/packages/a"),
            &ambient
        ),
        None
    );
    for extended in [json!("@tsconfig/node24"), json!(["../../tsconfig.json"])] {
        let Value::Object(config) = json!({ "extends": extended }) else {
            unreachable!()
        };
        assert_eq!(graph_config(&config, Path::new("/r/packages/a"), &ambient), None);
    }
}

#[cfg(unix)]
#[test]
fn the_manifests_name_the_packages_of_installed_ones_too() {
    let root = folder(
        "depended",
        &[
            (
                "packages/a/package.json",
                r#"{"dependencies": {"@w/b": "*", "@types/s__c": "1"}, "devDependencies": {"dev": "1", "@w/c": "*", "@w/tool": "*"}}"#,
            ),
            (
                "packages/b/package.json",
                r#"{"peerDependencies": {"peer": "1"}, "devDependencies": {"other-dev": "1"}}"#,
            ),
            ("node_modules/peer/package.json", r#"{"dependencies": {"deep": "1"}}"#),
            (
                "node_modules/dev/package.json",
                r#"{"dependencies": {"of-a-tool": "1"}}"#,
            ),
            ("packages/c/package.json", r#"{"dependencies": {"of-a-helper": "1"}}"#),
            (
                "packages/tool/package.json",
                r#"{"bin": "tool.js", "dependencies": {"of-a-tool": "1"}}"#,
            ),
            ("node_modules/@w/x", ""),
        ],
    );
    for name in ["b", "c", "tool"] {
        std::os::unix::fs::symlink(
            root.join("packages").join(name),
            root.join("node_modules/@w").join(name),
        )
        .unwrap();
    }
    let mut found: Vec<String> = packages::depended_on(&root.join("packages/a")).into_iter().collect();
    found.sort();
    assert_eq!(
        found,
        ["@s/c", "@w/b", "@w/c", "@w/tool", "deep", "dev", "of-a-helper", "peer"]
    );
}

#[test]
fn a_pattern_does_not_match_a_name_shorter_than_itself() {
    let root = folder(
        "patterns",
        &[
            ("a.d.ts", "declare module 'aba' { interface A {} }\nexport {};"),
            ("node_modules/aba/index.d.ts", "export {};"),
        ],
    );
    assert_eq!(
        needs(&graph(&root, &["a.d.ts"], &["ab*ba"]), "a.d.ts"),
        Some(&package(&["aba"]))
    );
    assert_eq!(
        needs(&graph(&root, &["a.d.ts"], &["*"]), "a.d.ts"),
        Some(&vec![Need::Always])
    );
}

#[test]
fn own_type_packages_that_the_graph_asks_for_rule_it_out() {
    let root = folder(
        "own-types",
        &[
            ("types/a.d.ts", "/// <reference types=\"node\" />\nexport {};"),
            ("packages/a/node_modules/@types/node/index.d.ts", ""),
            ("packages/b/node_modules/@types/other/index.d.ts", ""),
        ],
    );
    let graph = graph(&root, &["types/a.d.ts"], &[]);
    assert!(has_own_types(&graph, &root.join("packages/a"), &root));
    assert!(!has_own_types(&graph, &root.join("packages/b"), &root));
}

#[test]
fn only_sources_outside_node_modules_are_the_packages_own() {
    let folder = Path::new("/r/packages/a");
    assert!(is_own("/r/packages/a/src/x.ts", folder));
    assert!(!is_own("/r/packages/a/node_modules/x/index.d.ts", folder));
    assert!(!is_own("/r/packages/ab/x.ts", folder));
}

#[test]
fn the_compilers_own_libraries_are_no_part_of_the_graph() {
    let compiler = Path::new("/r/node_modules/ts/lib/tsc");
    assert!(is_library("bundled:///libs/lib.dom.d.ts", compiler));
    assert!(is_library("/r/node_modules/ts/lib/lib.dom.d.ts", compiler));
    assert!(!is_library("/r/node_modules/other/lib/lib.d.ts", compiler));
}

fn turns(name: &str, files: &[(&str, &str)]) -> Vec<usize> {
    let root = folder(name, files);
    let graph = graph(&root, &files.iter().map(|(file, _)| *file).collect::<Vec<_>>(), &[]);
    (0..files.len()).map(|at| graph.order.turn(at)).collect()
}

#[test]
fn a_file_that_an_earlier_one_loads_again_is_named_before_it() {
    assert_eq!(
        turns("no-cycle", &[("a.d.ts", ""), ("b.d.ts", "import './a';")]),
        [0, 1]
    );
    assert_eq!(
        turns("cycle", &[("b.d.ts", "import './a';"), ("a.d.ts", "import './b';")]),
        [1, 0]
    );
    assert_eq!(
        turns(
            "folder",
            &[
                ("c.ts", ""),
                ("x/b.ts", "import '.';"),
                ("x/index.ts", "import './b.js';")
            ]
        ),
        [0, 2, 1]
    );
    let nested = [
        ("y.ts", "import './w';"),
        ("g.ts", "import './x';"),
        ("w.ts", ""),
        ("x.ts", "import './w';"),
    ];
    assert_eq!(turns("nested", &nested), [2, 3, 1, 0]);
    let packages = [
        (
            "node_modules/undici-types/index.d.ts",
            "/// <reference types=\"node\" />",
        ),
        (
            "node_modules/@types/node/index.d.ts",
            "import type { A } from 'undici-types';",
        ),
        ("node_modules/typed/lib/b.d.ts", "import 'typed';"),
        ("node_modules/typed/lib/a.d.mts", ""),
        ("node_modules/typed/lib/a.d.ts", "export type B = import('./b.js').B;"),
        (
            "node_modules/typed/package.json",
            r#"{"name": "typed", "exports": {".": "./lib/a.js"}}"#,
        ),
        ("node_modules/typed/lib/a.js", ""),
    ];
    assert_eq!(turns("packages", &packages), [1, 0, 3, 4, 2, 5, 6]);
}

#[test]
fn an_order_is_kept_with_files_left_out_and_others_behind() {
    let files: Vec<String> = ["/a", "/b", "/c"].map(String::from).to_vec();
    let order = graph::order::Order::of(&files, &[&[], &[], &[]]);
    let kept = |program: &[&str]| order.is_kept(program.iter().map(|file| file.to_string()).collect::<Vec<_>>().iter());
    assert!(kept(&["/a", "/c", "/own"]) && kept(&["/own"]) && kept(&[]));
    assert!(!kept(&["/c", "/a"]) && !kept(&["/own", "/a"]) && !kept(&["/a", "/own", "/b"]));
}

#[test]
fn only_a_config_that_names_the_ambient_files_and_no_other_is_narrowed() {
    let ambient = |files: &[&str]| Ambient {
        files: files.iter().map(|file| file.to_string()).collect(),
        ..Ambient::default()
    };
    let names = |listed: Value, files: &[&str]| match json!({ "files": listed }) {
        Value::Object(config) => names_only(&config, Path::new("/r/app"), &ambient(files)),
        _ => unreachable!(),
    };
    assert!(names(json!(["../b.d.ts", "../a.d.ts"]), &["/r/b.d.ts", "/r/a.d.ts"]));
    assert!(!names(json!(["../a.d.ts", "../b.d.ts"]), &["/r/b.d.ts", "/r/a.d.ts"]));
    assert!(!names(json!(["../a.d.ts", "./runner.d.ts"]), &["/r/a.d.ts"]));
    assert!(!names(json!(["../a.d.ts"]), &["/r/a.d.ts", "/r/app/own.d.ts"]));
    assert!(!names(json!([]), &[]));
}
