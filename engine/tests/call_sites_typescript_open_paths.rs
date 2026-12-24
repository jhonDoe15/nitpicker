use serde_json::Value;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);
const USED: &str = "export function useX(limit = 3) { const a = limit; const b = limit * 2; return { a, b }; }\n";
const PLAIN: &str = "import { useX } from './use-x';\nexport const c = useX().a;\nexport const d = useX().a;\n";

fn reported(callers: &[&str], extra: &[(&str, &str)]) -> bool {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!("nitpicker-open-paths-{}-{run}", std::process::id()));
    let project = work.join("lib");
    let files = [("src/use-x.ts", USED), ("src/c.ts", PLAIN)];
    for (file, text) in files.iter().chain(extra) {
        let path = project.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    let listed: Vec<&str> =
        files.iter().chain(extra).map(|(file, _)| *file).filter(|file| !callers.contains(file)).collect();
    std::fs::write(work.join("files.txt"), listed.join("\n")).expect("files");
    std::fs::write(work.join("callers.txt"), callers.join("\n")).expect("callers");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["call-sites", "--out", "out.json", "--project", "lib", "--files", "files.txt"])
        .args(["--callers", "callers.txt"])
        .current_dir(&work)
        .status()
        .expect("engine");
    assert!(status.success());
    let text = std::fs::read_to_string(work.join("out.json")).expect("report");
    std::fs::remove_dir_all(&work).expect("cleanup");
    let report: Value = serde_json::from_str(&text).expect("json");
    let rows = |key: &str| report[key].as_array().expect("rows").len();
    assert_eq!(rows("needlessParameters"), rows("unreadFields"), "{text}");
    rows("needlessParameters") == 1
}

#[test]
fn a_borrowed_function_is_used_as_a_value() {
    assert!(reported(&[], &[]));
    for call in ["useX.bind(null, 3)().b", "useX.call(null, 3).b", "useX.apply(null, [3]).b"] {
        let caller = format!("import {{ useX }} from './use-x';\nexport const e = {call};\n");
        assert!(!reported(&[], &[("src/e.ts", &caller)]), "{call}");
    }
    let named = "import { useX } from './use-x';\nexport const e = useX.name;\n";
    assert!(reported(&[], &[("src/e.ts", named)]));
}

fn loads(path: &str) -> bool {
    let caller = format!("export const e = async (name: string) => (await import({path})).useX(9).b;\n");
    !reported(&[], &[("src/pages/e.ts", &caller)])
}

#[test]
fn a_path_built_at_run_time_reaches_what_its_fixed_part_allows() {
    let reaching = ["`../${name}.js`", "'../' + name", "`../use-${name}`", "`@/${name}`", "`~/src/${name}.ts`"];
    for path in reaching {
        assert!(loads(path), "{path}");
    }
    for path in ["`./${name}.js`", "`../${name}.json`", "`../use-y${name}`", "`../${name}-y.js`", "`node:${name}`"] {
        assert!(!loads(path), "{path}");
    }
}

#[test]
fn a_caller_outside_the_listed_files_keeps_the_list_open() {
    let deep = "import { useX } from '@x/lib/src/use-x';\nexport const e = useX(4).b;\n";
    assert!(!reported(&["../app/src/n.ts"], &[("../app/src/n.ts", deep)]));
    assert!(reported(&["../app/src/n.ts"], &[("../app/src/n.ts", "export const useXy = 1;\n")]));
    assert!(reported(&["gone.ts"], &[]));
}

#[test]
fn an_inline_module_script_is_a_caller() {
    let script = "<body><script type=\"module\">\nimport { useX } from './src/use-x.js';\nuseX(4).b;\n</script></body>";
    assert!(!reported(&["index.html"], &[("index.html", script)]));
    let prose = "<p>useX</p><script type=\"module\" src=\"./src/c.ts\"></script>";
    assert!(reported(&["index.html"], &[("index.html", prose)]));
}
