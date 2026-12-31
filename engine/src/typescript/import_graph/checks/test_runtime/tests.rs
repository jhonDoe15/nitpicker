use super::findings;
use super::references::{Reference, references};
use super::source_hash::whole_file_hash;
use crate::project::rows::{Classification, Row};
use crate::typescript::import_graph::checks::Cruised;
use crate::typescript::import_graph::checks::view::View;
use crate::typescript::runner::{Project, Request};
use serde_json::{Value, json};
use std::path::PathBuf;

const APP: &str = "packages/app";

/// A repository of two packages, of which the first is the project and has the second installed as a link.
struct Repository(PathBuf);

impl Drop for Repository {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("the test's folder");
    }
}

impl Repository {
    fn new(name: &str, files: &[(&str, &str)]) -> Repository {
        let root = std::env::temp_dir().join(format!("nitpicker-test-runtime-{}-{name}", std::process::id()));
        let repository = Repository(root);
        for (file, text) in files {
            repository.write(file, text);
        }
        for package in ["app", "lib"] {
            repository.write(
                &format!("packages/{package}/package.json"),
                "{\"main\":\"src/uniq.ts\"}",
            );
        }
        for file in ["src/uniq.ts", "src/uniq.test.ts", "test/helpers.ts"] {
            repository.write(&format!("packages/lib/{file}"), "export const uniq = 1;\n");
        }
        repository
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        std::fs::write(path, text).expect("a file");
    }

    #[cfg(unix)]
    fn linked(self) -> Repository {
        let scope = self.0.join(APP).join("node_modules/@scope");
        std::fs::create_dir_all(&scope).expect("a folder");
        std::os::unix::fs::symlink(self.0.join("packages/lib"), scope.join("lib")).expect("a link");
        self
    }

    fn project(&self) -> Project {
        let listed = self.0.join("files.json");
        std::fs::write(&listed, r#"{"all":[],"roots":{},"missing":[]}"#).expect("a file");
        let root = self.0.join(APP);
        let request = json!({
            "runner": "dependency-graph", "analyzer": "test-runtime", "projectRoot": root, "liveProjectRoot": root,
            "policy": null, "files": listed,
        });
        let file = self.0.join("request.json");
        std::fs::write(&file, request.to_string()).expect("a file");
        Project::open(Request::read(&file).expect("a request")).expect("a project")
    }

    /// The rows for a graph of these files and their imports, each a name, the file it leads to and its kind.
    fn rows(&self, graph: &[(&str, &[[&str; 3]])]) -> Vec<Row> {
        let dependency = |[module, resolved, kind]: &[&str; 3]| -> Value {
            let system = if *kind == "require" { "cjs" } else { "es6" };
            json!({ "module": module, "resolved": resolved, "dependencyTypes": [kind], "moduleSystem": system,
                "dynamic": *kind == "dynamic-import" })
        };
        let modules: Vec<Value> = graph
            .iter()
            .map(|(source, imports)| {
                json!({ "source": source, "dependencies": imports.iter().map(dependency).collect::<Vec<_>>() })
            })
            .collect();
        let report = json!({ "modules": modules, "summary": { "violations": [] } });
        let cruised: Cruised = serde_json::from_value(report).expect("a report");
        findings(&View::new(&cruised.found().modules), &self.project()).expect("rows")
    }
}

fn categories(rows: &[Row]) -> Vec<&str> {
    let counted = rows.iter().filter(|row| row.rule == "category-count");
    counted
        .map(|row| row.identity.trim_start_matches("category:"))
        .collect()
}

fn broken(rows: &[Row]) -> Vec<(&str, &str)> {
    let enforced = rows
        .iter()
        .filter(|row| row.classification == Classification::Enforceable);
    enforced.map(|row| (row.path.as_str(), row.rule.as_str())).collect()
}

fn category_of(name: &str, text: &str, graph: &[(&str, &[[&str; 3]])]) -> String {
    let repository = Repository::new(name, &[("packages/app/tests/a.test.ts", text)]);
    categories(&repository.rows(graph)).join(" ")
}

#[test]
fn tells_how_a_test_reaches_production_code() {
    let source = ("src/a.ts", &[] as &[[&str; 3]]);
    let test = "tests/a.test.ts";
    let direct = [["../src/a", "src/a.ts", "local"]];
    assert_eq!(
        category_of("direct", "", &[(test, &direct), source]),
        "direct-production-runtime"
    );
    let named = "import('../src/a'); import(name);";
    assert_eq!(
        category_of("dynamic", named, &[(test, &direct), source]),
        "dynamic-production-runtime"
    );
    let types = [["../src/a", "src/a.ts", "type-only"]];
    assert_eq!(
        category_of("types", "", &[(test, &types), source]),
        "type-only-production-dependency"
    );
    let helped = [["./help", "tests/help.ts", "local"]];
    let graph = [(test, helped.as_slice()), ("tests/help.ts", direct.as_slice()), source];
    assert_eq!(category_of("helped", "", &graph), "transitive-production-runtime");
    let started = "spawn('fixtures/app-process.ts');";
    assert_eq!(
        category_of("started", started, &[(test, &[]), source]),
        "subprocess-production-runtime"
    );
    assert_eq!(
        category_of("nothing", "", &[(test, &[]), source]),
        "no-production-runtime"
    );
}

#[test]
fn reports_each_test_that_runs_nothing_and_leaves_contract_tests_out() {
    let files = [
        ("packages/app/tests/b.test.ts", "import './help';\n"),
        ("packages/app/tests/contract/c.test.ts", ""),
    ];
    let repository = Repository::new("report", &files);
    let rows = repository.rows(&[("tests/contract/c.test.ts", &[]), ("tests/b.test.ts", &[])]);
    let summary: Vec<(&str, f64)> = rows
        .iter()
        .filter(|row| row.rule == "test-runtime")
        .filter_map(|row| Some((row.message.as_str(), row.metric.as_ref()?.value)))
        .collect();
    let counts = [
        ("discoveredTests summary", 2.0),
        ("analyzedTests summary", 1.0),
        ("excludedTests summary", 1.0),
        ("findings summary", 1.0),
    ];
    assert_eq!(summary, counts);
    assert_eq!(broken(&rows), [("tests/b.test.ts", "no-production-runtime")]);
    let hash = whole_file_hash("import './help';\n", "tests/b.test.ts");
    assert_eq!(
        rows.last().expect("a row").identity,
        format!("test:tests/b.test.ts:source:{hash}")
    );
}

/// The browser tests under the root's `e2e` start the application themselves. A folder of that name in the source code
/// holds unit tests like any other.
#[test]
fn leaves_out_browser_tests_but_not_a_source_folder_named_like_theirs() {
    let files = [
        ("packages/app/e2e/login.spec.ts", ""),
        ("packages/app/e2e/support/page.ts", ""),
        ("packages/app/src/crypto/e2e/encrypt.test.ts", ""),
        ("packages/app/tests/none.test.ts", ""),
    ];
    let graph = files.map(|(file, _)| (file.trim_start_matches("packages/app/"), &[] as &[[&str; 3]]));
    let rows = Repository::new("browser", &files).rows(&graph);
    assert_eq!(
        broken(&rows),
        [
            ("src/crypto/e2e/encrypt.test.ts", "no-production-runtime"),
            ("tests/none.test.ts", "no-production-runtime")
        ]
    );
}

#[cfg(unix)]
#[test]
fn counts_the_production_code_of_a_package_beside_the_project() {
    let test = "tests/a.test.ts";
    let category = |name: &str, text: &str, graph: &[(&str, &[[&str; 3]])]| {
        let repository = Repository::new(name, &[("packages/app/tests/a.test.ts", text)]).linked();
        categories(&repository.rows(graph)).join(" ")
    };
    let alone = [(test, [].as_slice())];
    let direct = "direct-production-runtime";
    assert_eq!(category("named", "import '@scope/lib';", &alone), direct);
    assert_eq!(
        category("typed", "import type { A } from '@scope/lib';", &alone),
        "type-only-production-dependency"
    );
    assert_eq!(
        category("tested", "import '@scope/lib/test/helpers';", &alone),
        "no-production-runtime"
    );
    assert_eq!(category("unparsed", "import '@scope/lib'; const = ;", &alone), direct);
    let known = [["@scope/lib", test, "local"]];
    assert_eq!(
        category("known", "import '@scope/lib';", &[(test, &known)]),
        "no-production-runtime"
    );
    let sibling = |file: &str| {
        let imports = [["x", file, "local"]];
        category("sibling", "", &[(test, &imports), (file, &[])])
    };
    assert_eq!(sibling("../lib/src/uniq.ts"), direct);
    assert_eq!(sibling("../lib/test/helpers.ts"), "no-production-runtime");
    assert_eq!(sibling("../lib/src/missing.ts"), "no-production-runtime");
}

#[test]
fn reads_which_names_load_a_module() {
    let text = "import type { A } from 'types'; import { type B } from 'b'; import {} from 'empty'; import C from 'c';
        export {} from 'nothing'; export { D } from 'd'; export type * from 'e'; import f = require('f');
        require(`g`); import('h'); import('i', {}); import(name); require(name);";
    let found = references("a.ts", text);
    let shown: Vec<(&str, bool, bool)> = found
        .iter()
        .map(
            |Reference {
                 specifier,
                 runtime,
                 dynamic,
             }| (specifier.as_str(), *runtime, *dynamic),
        )
        .collect();
    let expected = [
        ("types", false, false),
        ("b", false, false),
        ("empty", true, false),
        ("c", true, false),
        ("nothing", false, false),
        ("d", true, false),
        ("e", false, false),
        ("f", true, false),
        ("g", true, false),
        ("h", true, true),
        ("i", true, false),
    ];
    assert_eq!(shown, expected);
    let written = references("a.vue", "<script>import a from 'a'; import('b')</script>");
    let written: Vec<(&str, bool)> = written
        .iter()
        .map(|named| (named.specifier.as_str(), named.dynamic))
        .collect();
    assert_eq!(written, [("a", false), ("b", true)]);
}

/// The names that load a module, then those that name only its types.
fn told_apart(path: &str, text: &str) -> [Vec<String>; 2] {
    let (loaded, typed): (Vec<Reference>, Vec<Reference>) =
        references(path, text).into_iter().partition(|named| named.runtime);
    [loaded, typed].map(|named| named.into_iter().map(|named| named.specifier).collect())
}

#[test]
fn reads_a_test_that_does_not_parse_as_the_compiler_does() {
    let text = "const = ;
        import type { A } from 't1'; import { type B, type C as D } from 't2'; export {} from 't3';
        export type * from 't4'; import type e = require('t5'); import { type F } from 't6';
        type G = import('none').G; vi.importActual<typeof import('none')>('none'); // import 'none'
        const s = \"import 'none'\"; const r = /['\"]/; o.require('none'); from('none');
        import h, { type I } from 'a'; import {} from 'b'; import { type } from 'c'; import { type as j } from 'd';
        import type from 'e'; export * as k from 'f'; import l = require('g'); require(`h`);
        const m = `${`${require('i')}`} import 'none'`; import('j').then(); import 'k'; import { n from 'l';";
    let loaded = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"];
    let typed = ["t1", "t2", "t3", "t4", "t5", "t6"];
    assert_eq!(told_apart("a.test.ts", text), [loaded.to_vec(), typed.to_vec()]);
}

#[test]
fn reads_the_scripts_of_a_component_and_not_its_markup() {
    let component = "<template>don't import 'none'</template>
        <script lang=\"ts\">import type { A } from 't1'; type B = import('none').B;</script>
        <script setup>import c from 'a';</script>";
    assert_eq!(told_apart("a.vue", component), [["a"], ["t1"]]);
    assert_eq!(
        told_apart(
            "a.astro",
            "---\nimport type d from 't1'; import e from 'a';\n---\n<p />"
        ),
        [["a"], ["t1"]]
    );
}

#[test]
fn keeps_the_hash_of_a_file_that_moves_with_what_it_imports() {
    assert_eq!(
        whole_file_hash("import('../src/a.js')", "tests/a.ts"),
        whole_file_hash("import('../../src/a')", "tests/b/a.ts")
    );
    assert_eq!(
        whole_file_hash("import '../src/index.ts'", "tests/a.ts"),
        whole_file_hash("import '../../src'", "tests/b/a.ts")
    );
    assert_ne!(
        whole_file_hash("import '../src/a'", "tests/a.ts"),
        whole_file_hash("import '../src/b'", "tests/a.ts")
    );
}
