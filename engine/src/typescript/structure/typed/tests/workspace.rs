//! The packages around a project, what they let others import and who imports the project.
use super::super::workspace::{importers, pnpm};
use super::{PRIVATE, case};
use serde_json::json;

#[test]
fn a_workspace_has_the_members_its_globs_name() {
    let case = case(
        "packages/app",
        &[
            (
                "package.json",
                r#"{ "name": "root", "private": true, "workspaces": ["./packages/**/", "!packages/old"] }"#,
            ),
            ("pnpm-workspace.yaml", "packages:\n  - 'tools/*'\n"),
            ("packages/app/package.json", PRIVATE),
            ("packages/lib/package.json", r#"{ "name": "lib", "main": "index.js" }"#),
            ("packages/old/package.json", r#"{ "name": "old" }"#),
            ("packages/nameless/package.json", "{}"),
            ("packages/broken/package.json", "{"),
            (
                "packages/lib/reports/quality/copy/package.json",
                r#"{ "name": "copy" }"#,
            ),
            ("packages/lib/dist/package.json", r#"{ "name": "built" }"#),
            ("packages/a/b/c/d/package.json", r#"{ "name": "deep" }"#),
            (
                "tools/build/package.json",
                r#"{ "name": "build", "exports": "./x.js", "private": true }"#,
            ),
            ("elsewhere/package.json", r#"{ "name": "elsewhere" }"#),
        ],
        &json!({}),
    );
    let workspace = case.workspace();
    let mut found: Vec<(String, &str, bool)> = (workspace.packages.iter())
        .map(|package| {
            (
                case.below(&[&package.dir]).remove(0),
                package.name.as_str(),
                package.published,
            )
        })
        .collect();
    let first: Vec<&str> = found.drain(..2).map(|(_, name, _)| name).collect();
    found.sort_unstable();
    assert_eq!(first, ["app", "root"]);
    assert_eq!(
        found,
        [
            ("packages/lib".to_string(), "lib", true),
            ("packages/lib/dist".to_string(), "built", false),
            ("tools/build".to_string(), "build", false),
        ]
    );
    let owner = |file: &str| workspace.owner(&case.path(file)).map(|package| package.name.as_str());
    assert_eq!(owner("packages/lib/src/index.ts"), Some("lib"));
    assert_eq!(owner("packages/library/index.ts"), Some("root"));
    assert_eq!(
        workspace.owner("/elsewhere/index.ts").map(|package| &package.name),
        None
    );
}

#[test]
fn the_packages_of_a_pnpm_workspace_are_a_block_or_in_brackets() {
    let cases: [(&str, &[&str]); 9] = [
        (
            "# all\npackages:\n    - 'apps/*'\n    - \"libs/**\"  # nested\n    - !apps/skip\ncatalog:\n  - none",
            &["apps/*", "libs/**", "!apps/skip"],
        ),
        ("packages:\n- apps/*\n- tools/*\n", &["apps/*", "tools/*"]),
        ("packages:\r\n-apps/*\r\n-   tools/*\r\n", &["apps/*", "tools/*"]),
        ("packages: ['apps/*', \"!apps/skip\"]\n", &["apps/*", "!apps/skip"]),
        (
            "packages: [\n  apps/*,\n  libs/*\n]\nother: []\n",
            &["apps/*", "libs/*"],
        ),
        ("packages:   [ apps/* ]\n", &["apps/*"]),
        ("other:\n  - esbuild\n", &[]),
        ("catalog:\n  react: 19.2.0\npackages:\n  - apps/*\n", &["apps/*"]),
        ("packages:\n", &[]),
    ];
    for (text, expected) in cases {
        assert_eq!(pnpm::packages(text), expected, "{text}");
    }
}

#[test]
fn a_package_lets_others_import_its_sources() {
    let case = case(
        "",
        &[
            (
                "package.json",
                r#"{ "name": "root", "private": true, "workspaces": ["packages/*"] }"#,
            ),
            (
                "packages/named/package.json",
                r#"{ "name": "named", "types": "./index.d.ts", "main": "./dist/index.js",
                "exports": { ".": { "import": "./source/main.ts" }, "./button": ["./source/button.ts"], "./x/*": "./source/x/*.ts" } }"#,
            ),
            ("packages/named/index.d.ts", ""),
            ("packages/named/dist/index.js", ""),
            ("packages/named/source/main.ts", ""),
            ("packages/named/source/button.ts", ""),
            (
                "packages/built/package.json",
                r#"{ "name": "built", "main": "./lib/index.js" }"#,
            ),
            ("packages/built/src/index.tsx", ""),
            ("packages/bare/package.json", r#"{ "name": "bare" }"#),
        ],
        &json!({}),
    );
    let (workspace, sources) = (case.workspace(), case.sources());
    let public = |name: &str| {
        let package = workspace
            .packages
            .iter()
            .find(|package| package.name == name)
            .expect("a package");
        case.below(&sources.public(package))
    };
    assert_eq!(
        public("named"),
        [
            "packages/named/dist/index.js",
            "packages/named/source/main.ts",
            "packages/named/source/button.ts",
            "packages/named/source/x/*.ts",
        ]
    );
    assert_eq!(public("built"), ["packages/built/src/index.tsx"]);
    assert_eq!(public("bare"), [""; 0]);
    let named = workspace.packages.iter().filter(|package| package.name != "root");
    let mut paths: Vec<(String, Vec<String>)> = named
        .flat_map(|package| sources.paths(std::slice::from_ref(package)))
        .map(|(pattern, targets)| (pattern, case.below(&targets[..1])))
        .collect();
    paths.sort_unstable();
    let path = |pattern: &str, target: &str| (pattern.to_string(), vec![target.to_string()]);
    assert_eq!(
        paths,
        [
            path("bare/*", "packages/bare/src/*"),
            path("built", "packages/built/src/index.tsx"),
            path("built/*", "packages/built/src/*"),
            path("named", "packages/named/dist/index.js"),
            path("named/*", "packages/named/src/*"),
        ]
    );
}

#[test]
fn importers_are_the_scripts_components_and_pages_that_name_the_package_in_any_way() {
    let case = case(
        "packages/lib",
        &[
            (
                "package.json",
                r#"{ "name": "root", "private": true, "workspaces": ["packages/*"] }"#,
            ),
            ("packages/lib/package.json", r#"{ "name": "@x/lib", "private": true }"#),
            ("packages/lib/src/deep.ts", "export function deep() {}\n"),
            ("packages/app/package.json", r#"{ "name": "@x/app", "private": true }"#),
            ("packages/app/src/named.ts", "import { deep } from '@x/lib/src/deep';\n"),
            (
                "packages/app/src/page.vue",
                "<script setup>\nimport '../../lib/src/deep.js';\n</script>\n",
            ),
            ("packages/app/src/other.ts", "import { join } from 'node:path';\n"),
            (
                "packages/app/index.html",
                "<script type=\"module\">import '../lib/src/deep.js';</script>\n",
            ),
            ("packages/web/package.json", r#"{ "name": "@x/web", "private": true }"#),
            (
                "packages/web/tsconfig.json",
                r#"{ "compilerOptions": { "paths": { "@deep/*": ["../lib/src/*"] } } }"#,
            ),
            ("packages/web/src/alias.ts", "import { deep } from '@deep/deep';\n"),
            (
                "packages/checked/package.json",
                r#"{ "name": "@x/checked", "private": true }"#,
            ),
            (
                "packages/checked/.nitpicker-diff-graph-1.config.mjs",
                "export default '@x/lib';\n",
            ),
            ("packages/checked/src/apart.ts", "export const apart = 1;\n"),
            (
                "scripts/build.ts",
                "import { deep } from '../packages/lib/src/deep.js';\n",
            ),
            ("scripts/other.ts", "export const other = 1;\n"),
        ],
        &json!({}),
    );
    let program = [
        case.path("packages/lib/src/deep.ts"),
        case.path("packages/app/src/named.ts"),
    ];
    let found = importers::outside(&case.places(), &case.workspace(), &program).expect("importers");
    let mut found = case.below(&found);
    found.sort_unstable();
    assert_eq!(
        found,
        [
            "packages/app/index.html",
            "packages/app/src/named.ts",
            "packages/app/src/page.vue",
            "packages/web/src/alias.ts",
            "scripts/build.ts",
        ]
    );
}

#[test]
fn a_folder_listed_outside_a_repository_leaves_installed_packages_out() {
    let case = case(
        "packages/app",
        &[
            ("packages/app/index.ts", ""),
            ("packages/lib/index.ts", ""),
            ("packages/lib/node_modules/dep/index.ts", ""),
            ("node_modules/hoisted/index.ts", ""),
        ],
        &json!({}),
    );
    let top = case.top.display().to_string();
    let listed = case.places().listed(&top, &|_| false).expect("the files");
    assert_eq!(listed, ["packages/app/index.ts", "packages/lib/index.ts"]);
}
