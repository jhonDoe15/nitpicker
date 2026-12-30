use super::folders;
use super::places::{package_of, places};
use super::{STORIES, Shipped};
use crate::project::coupling::{Edge, Files};
use crate::project::exceptions::Exceptions;
use crate::project::features::{Face, FeatureLayout, Roles};
use crate::project::glob::Globs;
use crate::project::rows::Row;
use serde_json::{Value, json};

fn roles() -> Roles {
    Roles::new(&FeatureLayout::default(), Face::TypeScript).expect("roles")
}

fn shipped() -> Shipped {
    Shipped(Globs::new(&STORIES).expect("globs"))
}

fn cycles(imports: &[(&str, &str)], exceptions: &Value) -> Vec<Row> {
    let edges = imports.iter().map(|(source, target)| Edge {
        source,
        target,
        type_only: false,
    });
    let mut names: Vec<&str> = imports.iter().flat_map(|(source, target)| [*source, *target]).collect();
    names.sort_unstable();
    names.dedup();
    let files = Files {
        names,
        edges: edges.collect(),
    };
    let exceptions = Exceptions::read(exceptions).expect("exceptions");
    folders::rows(&files, &roles(), (&exceptions, &shipped()))
}

#[test]
fn a_file_stands_for_its_folder_below_the_root() {
    let cases = [
        (
            "src/main/features/billing/api/pay.ts",
            "src/main/features/billing/api",
            false,
        ),
        ("src/main/features/billing/pay.ts", "src/main/features/billing", false),
        ("src/main/shared/deep/money.ts", "src/main/shared", false),
        ("src/main/composition-root/wire.ts", "src/main/composition-root", true),
        ("src/main/composition-root.ts", "src/main/composition-root.ts", true),
        ("src/main/data/store.ts", "src/main/data", false),
        ("src/tools/run.ts", "src/tools", false),
        ("src/index.ts", "src/index.ts", true),
    ];
    let files: Vec<&str> = cases.iter().map(|(file, ..)| *file).collect();
    let places = places(&files, &roles(), "src");
    for (file, group, wires) in cases {
        let place = &places.places[file];
        assert_eq!((place.group.as_str(), place.wires), (group, wires), "{file}");
    }
    assert_eq!(package_of("src/tools/run.ts", "src"), "tools");
    assert_eq!(package_of("src/index.ts", "src"), "(root)");
}

#[test]
fn each_folder_of_a_circle_is_told() {
    let circle = [("src/a/one.ts", "src/b/two.ts"), ("src/b/other.ts", "src/a/more.ts")];
    let rows = cycles(&circle, &Value::Null);
    let told: Vec<(&str, &str)> = rows
        .iter()
        .map(|row| (row.path.as_str(), row.identity.as_str()))
        .collect();
    assert_eq!(
        told,
        [("src/a/more.ts", "cycle:src/a"), ("src/b/other.ts", "cycle:src/b")]
    );
    assert!(
        rows[0]
            .message
            .starts_with("Folder src/a is in a dependency cycle with src/b. Move the shared types")
    );
    let accepted = json!([{ "rule": "package-cycle", "paths": ["src/a/**"], "reason": "known" }]);
    assert_eq!(cycles(&circle, &accepted).len(), 1);
}

#[test]
fn a_folder_and_one_inside_it_make_no_circle() {
    let nested = [("src/a/one.ts", "src/a/b/two.ts"), ("src/a/b/two.ts", "src/a/more.ts")];
    assert!(cycles(&nested, &Value::Null).is_empty());
}

#[test]
fn a_circle_of_features_that_their_own_rule_reports_is_left_to_it() {
    let (one, two) = ("src/features/one/index.ts", "src/features/two/index.ts");
    assert!(cycles(&[(one, two), (two, one)], &Value::Null).is_empty());
    let apart = [(one, two), ("src/features/two/other.ts", "src/features/one/other.ts")];
    assert_eq!(cycles(&apart, &Value::Null).len(), 2);
}

#[test]
fn stories_mocks_and_fixtures_do_not_ship() {
    for (file, ships) in [
        ("shared/button.tsx", true),
        ("shared/button.stories.tsx", false),
        ("shared/button.story.mts", false),
        ("shared/__mocks__/button.tsx", false),
        ("stories/button.tsx", false),
    ] {
        assert_eq!(shipped().takes(file), ships, "{file}");
    }
}
