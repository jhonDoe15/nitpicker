//! What the design rules are told of the packages, and what a published package shows its users.
use super::super::model::Model;
use super::super::model::published::{self, Surface};
use super::super::workspace::importers;
use super::{Case, PRIVATE, case};
use serde_json::{Value, json};
use std::collections::HashMap;

const BODY: &str = "export const read = (key: string) => key.trim();\n";
const WORKSPACE: (&str, &str) = (
    "package.json",
    r#"{ "name": "root", "private": true, "workspaces": ["packages/*"] }"#,
);

/// The packages judged, each with its entry and how many files are behind it.
fn depths(case: &Case, judged: &[&str]) -> Vec<(String, String, u32)> {
    let (places, workspace, sources) = (case.places(), case.workspace(), case.sources());
    let model = Model {
        places: &places,
        workspace: &workspace,
        sources: &sources,
        importers: importers::outside(&places, &workspace, &[]).expect("importers"),
        framework_defaults: Vec::new(),
    };
    let found = model.depths(judged, &mut HashMap::new()).expect("depths").into_iter();
    found.map(|depth| (depth.package, depth.file, depth.files)).collect()
}

fn depth(package: &str, file: &str, files: u32) -> (String, String, u32) {
    (package.to_string(), file.to_string(), files)
}

#[test]
fn a_built_library_is_judged_by_its_source_entry() {
    let case = case(
        "",
        &[
            WORKSPACE,
            (
                "packages/lib/package.json",
                r#"{ "name": "lib", "exports": { ".": "./dist/index.js" } }"#,
            ),
            ("packages/lib/dist/index.js", "export {};\n"),
            ("packages/lib/src/index.ts", "export const only = () => 1;\n"),
            ("packages/lib/src/internal/read.ts", BODY),
        ],
        &json!({}),
    );
    let judged = ["packages/lib/src/index.ts", "packages/lib/src/internal/read.ts"];
    assert_eq!(depths(&case, &judged), [depth("lib", "packages/lib/src/index.ts", 2)]);
}

#[test]
fn each_package_is_judged_and_a_project_of_one_by_its_folders() {
    let two = case(
        "",
        &[
            WORKSPACE,
            (
                "packages/lib/package.json",
                r#"{ "name": "lib", "exports": { ".": "./src/index.ts" } }"#,
            ),
            ("packages/lib/src/index.ts", BODY),
            ("packages/other/package.json", r#"{ "name": "other" }"#),
            ("packages/other/src/index.ts", BODY),
        ],
        &json!({}),
    );
    assert_eq!(
        depths(&two, &["packages/lib/src/index.ts", "packages/other/src/index.ts"]),
        [
            depth("lib", "packages/lib/src/index.ts", 1),
            depth("other", "packages/other/src/index.ts", 1),
        ]
    );
    let one = case("", &[("package.json", PRIVATE), ("src/index.ts", BODY)], &json!({}));
    assert_eq!(depths(&one, &["src/index.ts"]), [depth("src/", "src/index.ts", 1)]);
}

fn surface(manifest: &str, policy: &Value) -> (Case, Vec<String>, Surface) {
    let case = case(
        "",
        &[
            ("package.json", manifest),
            (
                "src/index.ts",
                "export { open } from './api';\nexport * from './shapes';\nexport { Widget as Gadget } from './widget';\n",
            ),
            (
                "src/api.ts",
                "export function open() {}\nexport function internal() {}\n",
            ),
            (
                "src/shapes.ts",
                "export interface Shape { size: number }\nexport function area() {}\n",
            ),
            ("src/widget.ts", "export class Widget {}\nexport class Hidden {}\n"),
            ("src/plugin.ts", "export function load() {}\n"),
        ],
        policy,
    );
    let (places, workspace, sources) = (case.places(), case.workspace(), case.sources());
    let entries = published::entry_files(&places, &workspace, &sources).expect("entries");
    let surface = Surface::of(&entries, &sources.paths(&workspace.packages));
    let entries = case.below(&entries);
    drop((places, workspace));
    (case, entries, surface)
}

#[test]
fn a_published_package_shows_what_its_entry_exports_through_re_exports() {
    let (case, entries, surface) = surface(r#"{ "name": "lib", "main": "src/index.ts" }"#, &json!({}));
    let covers = |file: &str, name: &str| surface.covers(&case.path(file), name);
    let whole = |file: &str| surface.covers_module(&case.path(file));
    assert_eq!(entries, ["src/index.ts"]);
    assert_eq!(
        [covers("src/api.ts", "open"), covers("src/api.ts", "internal")],
        [true, false]
    );
    assert_eq!(
        [covers("src/shapes.ts", "Shape"), covers("src/shapes.ts", "area")],
        [true, true]
    );
    assert_eq!(
        [covers("src/widget.ts", "Widget"), covers("src/widget.ts", "Hidden")],
        [true, false]
    );
    assert_eq!(
        ["src/index.ts", "src/shapes.ts", "src/api.ts", "src/widget.ts"].map(whole),
        [true, true, false, false]
    );
}

#[test]
fn a_layout_entry_point_is_shown_by_a_published_package_only_and_a_command_never() {
    let policy = json!({ "layout": { "entryPoints": ["src/plugin.ts"] } });
    let of = |manifest: &str| surface(manifest, &policy).1;
    assert_eq!(of(PRIVATE), [""; 0]);
    assert_eq!(
        of(r#"{ "name": "tool", "bin": "src/api.ts" }"#),
        ["src/index.ts", "src/plugin.ts"]
    );
}
