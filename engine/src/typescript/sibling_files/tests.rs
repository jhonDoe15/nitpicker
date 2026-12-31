use super::reach::{Package, Resolution, relevant_files};
use super::scans::scans_of;
use super::text::{Pattern, glob_matches, relative, replace_first_star, resolve};
use super::walk::Walk;
use crate::typescript::import_scan::Scanned;
use std::collections::HashSet;
use std::sync::Arc;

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
}

#[test]
fn a_glob_with_more_than_the_basic_form_is_read_in_the_dialect_of_the_option() {
    let cases = [
        ("reports/quality/**", "reports/quality/a.ts", true),
        ("src/{a,b}/**", "src/b/x.ts", true),
        ("src/{a,b}/**", "src/c/x.ts", false),
        ("src/page?.ts", "src/pages.ts", true),
        ("src/page?.ts", "src/page.ts", false),
        ("../../a/**", "../../a/x", true),
    ];
    for (glob, path, expected) in cases {
        assert_eq!(Pattern::new(glob).unwrap().is_match(path), expected, "{path} {glob}");
    }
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
        imports: imports.iter().map(ToString::to_string).collect(),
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
    let scans = [
        scan(&["app/thing"], true),
        scan(&["@w/core"], false),
        scan(&["~app/deep"], true),
        scan(&["../app/src/q"], false),
        scan(&["app2"], false),
        scan(&["ui/n"], false),
    ]
    .map(|scan| Some(Arc::new(scan)));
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
fn leads_a_path_to_the_closest_package_and_a_name_to_the_longest_match() {
    let package = |dir: &str, name: &str| Package {
        dir: dir.into(),
        name: name.into(),
    };
    let packages = [
        package("/w/app", "app"),
        package("/w/core", "@w/core"),
        package("/w/core/sub", "@w/core/sub"),
        package("/w/twin", "@w/core"),
    ];
    let aliases = [
        ("ab*b".to_string(), vec!["/w/app/*".to_string()]),
        ("zz".to_string(), vec!["/w/core".to_string()]),
    ];
    let files = ["/w/lib/a.ts".to_string()];
    let reached = |project: &str, name: &str| {
        let resolution = Resolution {
            project_root: project,
            packages: &packages,
            aliases: &aliases,
            base_url: None,
        };
        !relevant_files(&resolution, &files, &[Some(Arc::new(scan(&[name], false)))]).is_empty()
    };
    let cases = [
        ("/w/core/sub", "@w/core/sub/x", true),
        ("/w/core/sub", "../core/sub", true),
        ("/w/core/sub", "../core/subs", false),
        ("/w/core/sub", "@w/core/subs", false),
        ("/w/twin", "@w/core", false),
        ("/w/app", "abb", true),
        ("/w/app", "ab", true),
        ("/w/core", "zz", true),
        ("/w/core", "zzz", false),
        ("/w/app", "/w/app/x", false),
        ("/w/app", "../../../w/app/./x/", true),
    ];
    for (project, name, expected) in cases {
        assert_eq!(reached(project, name), expected, "{name} in {project}");
    }
    assert!(
        relevant_files(
            &Resolution {
                project_root: "/w/app",
                packages: &packages,
                aliases: &[],
                base_url: None
            },
            &files,
            &[None]
        )
        .is_empty()
    );
}

#[test]
fn walks_code_files_but_those_of_running_checks_in_utf16_order_and_only_submodules_of_nested_repositories() {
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
        ".nitpicker-diff-graph-1.config.mjs",
        "src/.nitpicker-diff-graph-2.config.mjs",
    ] {
        std::fs::write(package.join(file), "").unwrap();
    }
    let (project, sibling) = (
        root.join("app").to_string_lossy().to_string(),
        package.to_string_lossy().to_string(),
    );
    let nested = package.join("src/b").to_string_lossy().to_string();
    let walked = |submodules: &HashSet<String>| {
        let walk = Walk {
            project_root: &project,
            excluded: vec![Pattern::new("**/node_modules/**").unwrap()],
            submodules,
        };
        walk.code_files(std::slice::from_ref(&sibling)).unwrap()
    };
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
    assert_eq!(walked(&HashSet::new()), expected);
    std::fs::create_dir_all(package.join("src/b/.git")).unwrap();
    assert_eq!(walked(&HashSet::from([nested])), expected);
    let own: Vec<String> = expected
        .iter()
        .filter(|file| !file.contains("/src/b/"))
        .cloned()
        .collect();
    assert_eq!(walked(&HashSet::new()), own);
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
        excluded: Vec::new(),
        submodules: &HashSet::new(),
    };
    let found = walk.code_files(std::slice::from_ref(&sibling)).unwrap();
    std::fs::remove_dir_all(root).unwrap();
    let expected = ["own", "src"].map(|folder| format!("{sibling}/{folder}/reports/quality/a.ts"));
    assert_eq!(found, expected);
}

#[test]
fn takes_the_recorded_scan_of_an_unchanged_file_and_reads_the_others() {
    let root = std::env::temp_dir().join(format!("sibling-scans-{}", std::process::id()));
    let folder = root.join("scans");
    std::fs::create_dir_all(&folder).unwrap();
    let mut lines = Vec::new();
    let mut files = Vec::new();
    let mut written = |name: &str, line: &dyn Fn(&str, &str) -> String| {
        let file = root.join(name);
        std::fs::write(&file, "import 'read';").unwrap();
        let time = file.metadata().unwrap().modified().unwrap();
        let time = time.duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let file = file.to_string_lossy().to_string();
        lines.push(line(&file, &time.to_string()));
        files.push(file);
    };
    written("kept.ts", &|file, time| {
        format!(r#"{{"file":"{file}","size":14,"mtime":"{time}","imports":["a","\u0062\"c"],"reexports":true}}"#)
    });
    written("other-size.ts", &|file, time| {
        format!(r#"{{"file":"{file}","size":15,"mtime":"{time}","imports":["a"],"reexports":true}}"#)
    });
    written("gone.ts", &|_, _| String::new());
    written("other-time.ts", &|file, time| {
        format!(r#"{{"file":"{file}","size":14,"mtime":"{time}0","imports":["a"],"reexports":true}}"#)
    });
    written("no-time.ts", &|file, _| {
        format!(r#"{{"file":"{file}","size":14,"imports":["a"],"reexports":true}}"#)
    });
    written("odd-names.ts", &|file, time| {
        format!(r#"{{"file":"{file}","size":14,"mtime":"{time}","imports":[1,"a"]}}"#)
    });
    written("list.ts", &|file, time| format!(r#"["{file}",14,"{time}",["a"],true]"#));
    written("cut.ts", &|file, time| {
        format!(r#"{{"file":"{file}","size":14,"mtime":"{time}","#)
    });
    std::fs::remove_file(&files[2]).unwrap();
    std::fs::write(folder.join("one.jsonl"), lines.join("\n")).unwrap();
    let imports_of = |folder| -> Vec<Option<(String, bool)>> {
        let scans = scans_of(&files, folder).unwrap();
        let shown = scans
            .iter()
            .map(|scan| scan.as_ref().map(|scan| (scan.imports.join(" "), scan.reexports)));
        shown.collect()
    };
    let read = || Some(("read".to_string(), false));
    let expected = vec![
        Some(("a b\"c".to_string(), true)),
        read(),
        None,
        read(),
        read(),
        Some(("a".to_string(), false)),
        read(),
        read(),
    ];
    assert_eq!(imports_of(Some(&folder)), expected);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
    assert_eq!(imports_of(Some(&folder)), expected);
    assert_eq!(imports_of(None)[0], read());
    std::fs::remove_dir_all(root).unwrap();
}
