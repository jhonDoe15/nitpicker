use super::super::{FileInput, Input};
use super::narrowed;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;

const TARGET: &str =
    "export function load(url: string, options: { retries?: number }) { return [url, options.retries]; }";

struct Workspace {
    root: PathBuf,
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Workspace {
    fn new(name: &str) -> Workspace {
        let root = std::env::temp_dir().join(format!("nitpicker-narrow-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Workspace { root }
    }

    /// The outside files that the config keeps when the package `own` has these files, or none when it stays whole.
    fn kept(&self, files: &[(&str, &str)], is_unused_api: bool) -> Option<Vec<String>> {
        let path = |file: &str| self.root.join(file).to_string_lossy().into_owned();
        for (file, text) in files {
            std::fs::create_dir_all(self.root.join(file).parent().unwrap()).unwrap();
            std::fs::write(path(file), text).unwrap();
        }
        std::fs::create_dir_all(self.root.join("call")).unwrap();
        let config = json!({
            "extends": path("own/tsconfig.json"),
            "compilerOptions": { "paths": {
                "@w/own": [path("own/src/index.ts")], "@w/own/*": [path("own/src/*"), path("own/*")],
                "@w/other": [path("other/src/index.ts")], "@w/other/*": [path("other/src/*")],
            } },
            "files": files.iter().map(|(file, _)| path(file)).collect::<Vec<_>>(),
        });
        std::fs::write(path("call/tsconfig.json"), config.to_string()).unwrap();
        let entry = |file: &str| FileInput {
            path: file.into(),
            role: "production".into(),
            package_dir: None,
            inside_project: file.starts_with("own/"),
            ownable: file.starts_with("own/"),
        };
        let input = Input {
            react: true,
            files: files.iter().map(|(file, _)| (path(file), entry(file))).collect::<HashMap<_, _>>(),
        };
        let written = narrowed(&path("call/tsconfig.json"), is_unused_api.then_some(&input))?;
        let written: Value = serde_json::from_str(&std::fs::read_to_string(written).unwrap()).unwrap();
        let root = format!("{}/", self.root.to_string_lossy());
        let listed = written["files"].as_array().unwrap().iter().map(|file| file.as_str().unwrap().replace(&root, ""));
        Some(listed.filter(|file| !file.starts_with("own/")).collect())
    }
}

/// Whether an outside file with this text stays beside one that never does.
fn stays(name: &str, own: &str, text: &str) -> bool {
    let files = [
        ("own/src/index.ts", own),
        ("other/src/idle.ts", "import { other } from '@w/own';\nother();\n"),
        ("other/src/user.ts", text),
    ];
    Workspace::new(name).kept(&files, true).expect("idle.ts is left out").contains(&"other/src/user.ts".to_string())
}

#[test]
fn an_outside_file_that_names_no_target_is_left_out() {
    assert!(!stays("idle", TARGET, "import { size } from '@w/own';\nexport const twice = size * 2;\n"));
    assert!(stays("named", TARGET, "import { load } from '@w/own';\nload('/', {});\n"));
}

#[test]
fn a_package_without_targets_keeps_no_outside_file() {
    let files = [
        ("own/src/index.ts", "export const size = 1;"),
        ("other/src/user.ts", "import * as own from '@w/own';\nown.size;\n"),
    ];
    assert_eq!(Workspace::new("untargeted").kept(&files, true), Some(vec![]));
    let files =
        [("own/src/index.ts", TARGET), ("other/src/user.ts", "import { load } from '@w/own';\nload('/', {});\n")];
    assert_eq!(Workspace::new("design").kept(&files, false), Some(vec![]));
}

#[test]
fn files_that_change_every_program_stay() {
    for (name, text) in [
        ("global", "import '@w/own';\ndeclare global { interface Window { own: number } }\n"),
        ("augments", "import '@w/own';\ndeclare module '@w/own' { interface Options { more: number } }\n"),
        ("script", "interface Shared { more: number }\n"),
    ] {
        assert!(stays(name, "export const size = 1;", text), "{name}");
    }
}

#[test]
fn a_module_taken_as_a_whole_stays() {
    for (name, text) in [
        ("namespace", "import * as own from '@w/own';\nsend(own);\n"),
        ("namespace-type", "import type * as own from '@w/own/load';\n"),
        ("with-default", "import fallback, * as own from '@w/own';\nsend(own);\n"),
        ("star", "export * from '@w/own';\n"),
        ("star-as", "export * as own from \"@w/own\";\n"),
        ("dynamic", "export const own = import('@w/own');\n"),
        ("dynamic-commented", "export const own = import(/* webpackChunkName: 'own' */ '@w/own');\n"),
        ("required", "import '@w/own';\nconst own = require('@w/own');\n"),
        ("relative", "import * as own from '../../own/src/index.js';\nsend(own);\n"),
        ("template", "import '@w/own';\nexport const page = (name) => import(`../../own/src/${name}`);\n"),
        ("glob", "import '@w/own';\nexport const pages = import.meta.glob('../../own/src/*.ts');\n"),
        ("unresolved", "import * as own from '@w/own/gone';\nsend(own);\n"),
    ] {
        assert!(stays(name, TARGET, text), "{name}");
    }
    assert!(!stays(
        "external",
        TARGET,
        "import '@w/own';\nimport * as React from 'react';\nexport const lazy = import('react');\n"
    ));
    assert!(!stays("sideways", TARGET, "import '@w/own';\nimport * as idle from './idle';\nsend(idle);\n"));
}

#[test]
fn a_module_that_passes_the_package_on_is_followed() {
    let files = [
        ("own/src/index.ts", TARGET),
        ("other/src/index.ts", "export * from './barrel';\n"),
        ("other/src/barrel.ts", "export { load as fetchAll } from '@w/own';\n"),
        ("other/src/whole.ts", "import * as other from '@w/other';\nsend(other);\n"),
        ("other/src/renamed.ts", "import { fetchAll } from './index';\nfetchAll('/', {});\n"),
        ("other/src/idle.ts", "import { nothing } from './index';\n"),
    ];
    let kept =
        ["other/src/index.ts", "other/src/barrel.ts", "other/src/whole.ts", "other/src/renamed.ts"].map(String::from);
    assert_eq!(Workspace::new("barrel").kept(&files, true), Some(kept.to_vec()));
}

#[test]
fn a_default_export_is_followed_whatever_it_is_called() {
    let own =
        "export default function load(url: string, options: { retries?: number }) { return [url, options.retries]; }";
    assert!(stays("default", own, "import fetchAll from '@w/own';\nfetchAll('/', {});\n"));
    assert!(stays("default-as", own, "import { default as fetchAll } from '@w/own';\nfetchAll('/', {});\n"));
    assert!(!stays("default-external", own, "import '@w/own';\nimport React from 'react';\n"));
    let renamed = "const load = (options: { retries?: number }) => options.retries;\nexport { load as start };";
    assert!(stays("own-rename", renamed, "import { start } from '@w/own';\nstart({});\n"));
}

#[test]
fn a_type_that_holds_a_checked_member_is_followed() {
    let own = "interface Base { retries?: number }\nexport interface LoadOptions extends Base { url: string }\nexport interface Other { size: number }\n\
        export function load(first: Other, options: LoadOptions) { return [first, options.url]; }";
    assert!(stays("type", own, "import type { LoadOptions } from '@w/own';\nexport type Mine = LoadOptions;\n"));
    assert!(stays("base", own, "import type { Base } from '@w/own';\nexport type Mine = Base;\n"));
    assert!(!stays("other", own, "import type { Other } from '@w/own';\nexport type Mine = Other;\n"));
    let alias = "interface Base { retries?: number }\nexport type LoadOptions = Base & { url: string };\n\
        export function load(options: LoadOptions) { return options.url; }";
    assert!(stays("alias", alias, "import type { Base } from '@w/own';\nexport type Mine = Base;\n"));
    let foreign = "import type { Wrapped } from '@w/other';\ninterface Inner { size: number }\nexport function load(options: Wrapped) { return options; }\nexport type { Inner };";
    assert!(stays("foreign", foreign, "import type { Inner } from '@w/own';\nexport type Wrapped = Inner;\n"));
}

#[test]
fn a_cloned_element_counts_for_components_only() {
    let clones = "import '@w/own';\nimport { cloneElement } from 'react';\nexport const copy = (it) => cloneElement(it, { size: 1 });\n";
    assert!(!stays("clone-function", TARGET, clones));
    let files = [
        ("own/src/Box.tsx", "export const Box = ({ size }: { size: number }) => <div>{size}</div>;"),
        ("other/src/user.ts", clones),
        ("other/src/idle.ts", "import '@w/own';\n"),
    ];
    assert_eq!(Workspace::new("clone").kept(&files, true), Some(vec!["other/src/user.ts".to_string()]));
}

#[test]
fn a_name_written_with_an_escape_stays() {
    assert!(stays("escape", TARGET, "import { \\u006coad } from '@w/own';\n\\u006coad('/', {});\n"));
}
