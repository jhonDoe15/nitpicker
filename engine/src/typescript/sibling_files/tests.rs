use super::reach::{Package, Resolution, relevant_files};
use super::text::{glob_is_supported, glob_matches, relative, replace_first_star, resolve};
use super::walk::Walk;
use crate::typescript::import_scan::Scanned;
use std::collections::HashMap;

#[test]
fn matches_globs_like_node() {
    let cases = [
        ("../a/node_modules/x", "**/node_modules/**", false),
        ("../a/dist/x", "dist/**", false),
        ("dist/x", "dist/**", true),
        ("dist", "dist/**", false),
        ("a/node_modules/x", "**/node_modules/**", true),
        ("node_modules/x", "**/node_modules/**", true),
        ("../x", "**", false),
        ("../x", "*/x", false),
        ("a/.b/node_modules/x", "**/node_modules/**", false),
        ("a/b/x", "a/**/x", true),
        ("a/x", "a/**/x", true),
        ("a/b", "a/**/**", true),
        ("../a/b/x", "../**/x", true),
        ("../a/b/x", "../a/**", true),
        ("../sib/x", ".*/**", false),
        ("../sib/x", ".*/x", false),
        (".cache/x", ".*/x", true),
    ];
    for (path, glob, expected) in cases {
        assert_eq!(glob_matches(glob, path), expected, "{path} {glob}");
    }
    assert!(glob_is_supported("reports/quality/**"));
    assert!(!glob_is_supported("src/{a,b}/**"));
    assert!(!glob_is_supported("src/page?.ts"));
    assert!(!glob_is_supported("src//x"));
    assert!(!glob_is_supported("x/./a"));
    assert!(!glob_is_supported("x/../a"));
    assert!(glob_is_supported("../../a/**"));
}

#[test]
fn replaces_the_first_star_like_javascript() {
    let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
    let middle = units("$&-$$-$`-$'-$1-$");
    assert_eq!(
        String::from_utf16_lossy(&replace_first_star(&units("/r/*/src"), &middle)),
        "/r/*-$-/r/-/src-$1-$/src"
    );
    assert_eq!(
        String::from_utf16_lossy(&replace_first_star(&units("x*y*"), &middle)),
        "x*-$-x-y*-$1-$y*"
    );
}

#[test]
fn resolves_and_relates_paths_like_node() {
    assert_eq!(relative("/a/b/c", "/a/d"), "../../d");
    assert_eq!(relative("/a", "/a"), "");
    assert_eq!(resolve("/a/b", "../../../x/./y/"), "/x/y");
}

fn scan(imports: &[&str], reexports: bool) -> Scanned {
    Scanned {
        imports: imports.iter().map(|name| name.to_string()).collect(),
        reexports,
    }
}

#[test]
fn follows_names_aliases_relative_paths_and_reexports() {
    let package = |dir: &str, name: &str| Package {
        dir: dir.into(),
        name: name.into(),
    };
    let packages = [
        package("/w/app", "app"),
        package("/w/ui", "@w/ui"),
        package("/w/core", "@w/core"),
        package("/w/lib", "lib"),
    ];
    let aliases = [("~app/*".to_string(), vec!["/w/app/src/*".to_string()])];
    let resolution = Resolution {
        project_root: "/w/app",
        packages: &packages,
        aliases: &aliases,
        base_url: Some("/w"),
    };
    let files: Vec<String> = [
        "/w/ui/a.ts",
        "/w/ui/b.ts",
        "/w/core/index.ts",
        "/w/lib/x.ts",
        "/w/lib/y.ts",
        "/w/lib/z.ts",
    ]
    .map(String::from)
    .to_vec();
    let scans = HashMap::from([
        (files[0].clone(), scan(&["app/thing"], true)),
        (files[1].clone(), scan(&["@w/core"], false)),
        (files[2].clone(), scan(&["~app/deep"], true)),
        (files[3].clone(), scan(&["../app/src/q"], false)),
        (files[4].clone(), scan(&["app2"], false)),
        (files[5].clone(), scan(&["ui/n"], false)),
    ]);
    assert_eq!(
        relevant_files(&resolution, &files, &scans),
        [
            "/w/ui/a.ts",
            "/w/ui/b.ts",
            "/w/core/index.ts",
            "/w/lib/x.ts",
            "/w/lib/z.ts"
        ]
    );
}

#[test]
fn walks_code_files_in_utf16_order_and_hands_back_nested_repositories() {
    let root = std::env::temp_dir().join(format!("sibling-walk-{}", std::process::id()));
    let package = root.join("pkg");
    for directory in ["src/b", ".cache", "node_modules/m"] {
        std::fs::create_dir_all(package.join(directory)).unwrap();
    }
    for file in [
        "src/b/z.ts",
        "src/a.tsx",
        "src/\u{ff5e}.ts",
        "src/\u{1f600}.ts",
        "src/x.d.ts",
        ".cache/c.ts",
        "node_modules/m/i.js",
        "README.md",
    ] {
        std::fs::write(package.join(file), "").unwrap();
    }
    let (project, sibling) = (
        root.join("app").to_string_lossy().to_string(),
        package.to_string_lossy().to_string(),
    );
    let globs = ["**/node_modules/**".to_string()];
    let walk = Walk {
        project_root: &project,
        excluded_globs: &globs,
    };
    let found = walk.code_files(std::slice::from_ref(&sibling)).unwrap();
    let expected: Vec<String> = [
        "node_modules/m/i.js",
        "src/a.tsx",
        "src/b/z.ts",
        "src/\u{1f600}.ts",
        "src/\u{ff5e}.ts",
    ]
    .iter()
    .map(|file| format!("{sibling}/{file}"))
    .collect();
    assert_eq!(found, expected);
    std::fs::create_dir_all(package.join("src/b/.git")).unwrap();
    assert!(walk.code_files(std::slice::from_ref(&sibling)).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn skips_the_report_folder_of_a_package_but_not_a_folder_that_only_shares_its_name() {
    let root = std::env::temp_dir().join(format!("sibling-reports-{}", std::process::id()));
    let package = root.join("pkg");
    for directory in [
        "reports/quality/copies",
        "nested/reports/quality",
        "src/reports/quality",
        "own/reports/quality",
    ] {
        std::fs::create_dir_all(package.join(directory)).unwrap();
        std::fs::write(package.join(directory).join("a.ts"), "").unwrap();
    }
    for manifest in [
        "package.json",
        "nested/package.json",
        "own/package.json",
        "own/reports/quality/package.json",
    ] {
        std::fs::write(package.join(manifest), "{}").unwrap();
    }
    let (project, sibling) = (
        root.join("app").to_string_lossy().to_string(),
        package.to_string_lossy().to_string(),
    );
    let walk = Walk {
        project_root: &project,
        excluded_globs: &[],
    };
    let found = walk.code_files(std::slice::from_ref(&sibling)).unwrap();
    std::fs::remove_dir_all(root).unwrap();
    let expected = ["own", "src"].map(|folder| format!("{sibling}/{folder}/reports/quality/a.ts"));
    assert_eq!(found, expected);
}
