use std::path::PathBuf;
use std::process::Command;

fn reported(name: &str, files: &[(&str, &str)]) -> Vec<(String, u64)> {
    let root: PathBuf = std::env::temp_dir().join(format!("np-libraries-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    std::fs::write(root.join("list.txt"), names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["stated-values", "--rules", "second-library", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("list.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine");
    assert!(status.success());
    let text = std::fs::read_to_string(root.join("out.json")).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(report["handBacks"], serde_json::json!([]));
    let _ = std::fs::remove_dir_all(&root);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|it| {
            (
                it["file"].as_str().expect("file").to_string(),
                it["line"].as_u64().expect("line"),
            )
        })
        .collect()
}

fn at(file: &str, line: u64) -> (String, u64) {
    (file.to_string(), line)
}

const DATE_FNS: &str = "import { format } from 'date-fns';\n";
const DAYJS: &str = "import dayjs from 'dayjs';\n";

#[test]
fn the_library_fewer_files_import_is_reported() {
    let lazy = "export const day = async () => (await import('dayjs')).default;\n";
    let found = reported(
        "minority",
        &[
            ("src/a.ts", DATE_FNS),
            ("src/b.ts", DATE_FNS),
            ("src/c.ts", DATE_FNS),
            ("src/d.ts", DAYJS),
            ("src/e.ts", lazy),
        ],
    );
    assert_eq!(found, [at("src/d.ts", 1), at("src/e.ts", 1)]);
}

#[test]
fn types_tests_bridges_pickers_and_other_packages_are_left_alone() {
    let types = "import type { Dayjs } from 'dayjs';\nimport { type Dayjs as Other } from 'dayjs';\n";
    let bridge = "import dayjs from 'dayjs';\nimport { parse } from 'date-fns';\n";
    let picker = "import { DatePicker } from 'antd';\nimport dayjs from 'dayjs';\n";
    let found = reported(
        "quiet",
        &[
            ("src/a.ts", DATE_FNS),
            ("src/types.ts", types),
            ("src/bridge.ts", bridge),
            ("src/picker.tsx", picker),
            ("src/a.test.ts", DAYJS),
            (
                "src/b.ts",
                "import pg from 'got-extra';\nimport local from './dayjs';\n",
            ),
            ("other/package.json", "{}"),
            ("other/c.ts", DAYJS),
        ],
    );
    assert_eq!(found, []);
}

#[test]
fn java_and_rust_libraries_are_grouped_by_job() {
    let gson = "import com.google.gson.Gson;\nclass A {}\n";
    let jackson = "import com.fasterxml.jackson.databind.ObjectMapper;\nclass B {}\n";
    let found = reported(
        "jvm",
        &[
            ("src/A.java", gson),
            ("src/B.java", jackson),
            ("src/C.java", jackson),
            ("src/lib.rs", "use reqwest::Client;\n"),
            ("src/b.rs", "use reqwest::{Response, Url};\n"),
            ("src/c.rs", "use ureq::Agent;\n"),
        ],
    );
    assert_eq!(found, [at("src/A.java", 1), at("src/c.rs", 1)]);
}

#[test]
fn a_rust_module_of_the_crate_is_not_a_library() {
    let found = reported(
        "local",
        &[
            ("src/a.rs", "use chrono::Utc;\n"),
            ("src/b.rs", "use time::now;\n"),
            ("src/time.rs", "pub fn now() {}\n"),
        ],
    );
    assert_eq!(found, []);
}

#[test]
fn ties_adapters_build_scripts_and_required_libraries_are_quiet() {
    let moment = "import moment from 'moment';\n";
    let found = reported(
        "forced",
        &[
            ("src/a.ts", DATE_FNS),
            ("src/b.ts", moment),
            ("antd/package.json", "{}"),
            ("antd/a.ts", DATE_FNS),
            ("antd/b.ts", DATE_FNS),
            ("antd/c.ts", DAYJS),
            ("antd/d.tsx", "import { Button } from 'antd';\n"),
            ("web/package.json", "{}"),
            ("web/a.ts", "import axios from 'axios';\n"),
            ("web/b.ts", "import axios from 'axios';\n"),
            ("web/adapters/got.ts", "import got from 'got';\n"),
            ("web/vite.config.ts", "import got from 'got';\n"),
            ("src/lib.rs", "use reqwest::Client;\n"),
            ("src/x.rs", "use reqwest::Client;\n"),
            ("build.rs", "use ureq::Agent;\n"),
            ("src/Duration.java", "import org.joda.time.DateTime;\n"),
            ("src/Other.java", "import org.joda.time.DateTime;\n"),
            ("src/Wait.java", "import java.time.Duration;\n"),
        ],
    );
    assert_eq!(found, []);
}

#[test]
fn re_exports_grouped_use_lists_and_renames_are_read() {
    let found = reported(
        "forms",
        &[
            ("src/a.ts", "import axios from 'axios';\n"),
            ("src/b.ts", "import axios from 'axios';\n"),
            ("src/c.ts", "export * from 'ky';\n"),
            ("src/d.ts", "import got = require('got');\n"),
            ("src/a.rs", "use reqwest::Client;\n"),
            ("src/b.rs", "use reqwest::Client;\n"),
            ("src/c.rs", "use {ureq::Agent, std::fmt};\n"),
            ("src/d.rs", "use isahc as http;\n"),
        ],
    );
    assert_eq!(
        found,
        [
            at("src/c.rs", 1),
            at("src/c.ts", 1),
            at("src/d.rs", 1),
            at("src/d.ts", 1)
        ]
    );
}
