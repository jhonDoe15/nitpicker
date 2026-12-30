use super::stability::{self, Place, Places};
use super::{Edge, Files, file_rows, package_rows, packages, summary_rows};
use crate::project::rows::Row;
use serde_json::json;

fn edge<'g>(source: &'g str, target: &'g str) -> Edge<'g> {
    Edge {
        source,
        target,
        type_only: false,
    }
}

fn first_folder(file: &str) -> String {
    file.split('/').next().unwrap_or_default().to_string()
}

fn values<'r>(rows: &'r [Row], start: &str) -> Vec<(&'r str, f64)> {
    rows.iter()
        .filter(|row| row.identity.starts_with(start))
        .filter_map(|row| row.metric.as_ref())
        .map(|metric| (metric.name.as_str(), metric.value))
        .collect()
}

#[test]
fn counts_files_imports_and_packages() {
    let files = Files {
        names: vec!["alpha/a", "alpha/b", "hub/h", "hub/i"],
        edges: vec![
            edge("alpha/a", "hub/h"),
            Edge {
                type_only: true,
                ..edge("alpha/b", "hub/h")
            },
            edge("hub/h", "hub/i"),
        ],
    };
    let packages = packages(&files, first_folder);
    let summary = summary_rows(&files, packages.len());
    assert_eq!(
        values(&summary, "summary:"),
        [
            ("modules", 4.0),
            ("dependencies", 3.0),
            ("runtimeDependencies", 2.0),
            ("typeOnlyDependencies", 1.0),
            ("packages", 2.0),
        ]
    );
    let hub: Vec<Row> = file_rows(&files)
        .into_iter()
        .filter(|row| row.path == "hub/h")
        .collect();
    assert_eq!(
        values(&hub, "module:"),
        [
            ("fanIn", 2.0),
            ("fanOut", 1.0),
            ("totalCoupling", 3.0),
            ("instability", 0.3333),
            ("runtimeFanIn", 1.0),
            ("runtimeFanOut", 1.0),
            ("runtimeInstability", 0.5),
        ]
    );
    assert_eq!(
        values(&package_rows(&packages), "package:alpha:"),
        [
            ("modules", 2.0),
            ("fanIn", 0.0),
            ("fanOut", 1.0),
            ("instability", 1.0),
            ("internalEdges", 0.0),
            ("edgeDensity", 0.0),
            ("connectedComponents", 2.0),
            ("largestComponentShare", 0.5),
        ]
    );
}

#[test]
fn a_file_without_imports_has_no_instability() {
    let files = Files {
        names: vec!["alone/a"],
        edges: Vec::new(),
    };
    assert!(
        file_rows(&files)
            .iter()
            .all(|row| !row.identity.to_lowercase().contains("instability"))
    );
    let packages = package_rows(&packages(&files, first_folder));
    assert!(packages.iter().all(|row| !row.identity.ends_with("edgeDensity")));
}

const STABLE: &str = "stable/s";

fn directions(type_only: bool, wires: bool) -> Vec<Row> {
    let files = Files {
        names: vec!["leaf/q", "p1/a", "p2/a", STABLE, "volatile/v"],
        edges: vec![
            edge("p1/a", STABLE),
            edge("p2/a", STABLE),
            Edge {
                type_only,
                ..edge(STABLE, "volatile/v")
            },
            edge("volatile/v", "leaf/q"),
        ],
    };
    let place = |file: &&'static str| {
        let place = Place {
            group: first_folder(file),
            feature: None,
            is_public: false,
            wires: wires && *file == STABLE,
        };
        (*file, place)
    };
    let places = Places {
        places: files.names.iter().map(place).collect(),
        noun: "folder",
    };
    stability::rows(&files, &places)
}

#[test]
fn a_part_must_not_depend_on_a_less_stable_one() {
    let rows = directions(false, false);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].path, "stable");
    assert_eq!(rows[0].identity, "package-edge:stable->volatile");
    assert_eq!(rows[0].message, "stable depends on less stable package volatile");
    let cause = rows[0].cause.as_ref().expect("a cause");
    assert_eq!(cause["folders"], json!(["stable"]));
    let units: Vec<&str> = cause["units"]
        .as_array()
        .expect("units")
        .iter()
        .filter_map(|unit| unit["unit"].as_str())
        .collect();
    assert_eq!(units, ["folder leaf", "folder p1", "folder p2", "folder volatile"]);
    assert_eq!(rows[1].metric.as_ref().map(|metric| metric.value), Some(0.1667));
}

#[test]
fn types_and_the_code_that_wires_may_point_anywhere() {
    assert!(directions(true, false).is_empty());
    assert!(directions(false, true).is_empty());
}
