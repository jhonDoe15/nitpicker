//! Holds the design facts of the typed checks to those recorded in `fixtures/typescript-design/cases.json`: scripts with
//! documented types, CommonJS modules, overloads, accessor pairs and globals.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

fn compiler() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("NITPICKER_TYPESCRIPT_COMPILER") {
        return Some(PathBuf::from(named));
    }
    let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        ("macos", "x86_64") => "darwin-x64",
        ("macos", "aarch64") => "darwin-arm64",
        _ => return None,
    };
    let installed = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../node_modules/@typescript/typescript-{platform}/lib/tsc"));
    installed.is_file().then_some(installed)
}

fn write(root: &Path, file: &str, text: &str) -> PathBuf {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
    std::fs::write(&path, text).expect("file");
    path
}

fn facts(compiler: &Path, root: &Path, files: &serde_json::Map<String, Value>) -> Value {
    let mut names: Vec<&String> = files.keys().collect();
    names.sort_unstable();
    for (file, text) in files {
        write(root, file, text.as_str().expect("text"));
    }
    let options = json!({
        "strict": true, "exactOptionalPropertyTypes": true, "noUncheckedIndexedAccess": true,
        "noPropertyAccessFromIndexSignature": true, "allowJs": true, "checkJs": false, "module": "preserve",
        "target": "esnext", "jsx": "react-jsx", "types": [], "skipLibCheck": true, "noEmit": true,
    });
    let project = write(
        root,
        "tsconfig.json",
        &json!({ "compilerOptions": options, "files": names }).to_string(),
    );
    let listed: Vec<Value> = (names.iter())
        .map(|file| json!([root.join(file), { "path": file, "frameworkDefault": false }]))
        .collect();
    let input = json!({ "files": listed, "anySpecifier": false, "pathPrefixes": [], "published": false });
    let input = write(root, "design.json", &input.to_string());
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-typed", "--checks", "design", "--compiler"])
        .arg(compiler)
        .arg("--project")
        .arg(&project)
        .args(["--input", &format!("design={}", input.display())])
        .output()
        .expect("engine runs");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let report: Value = serde_json::from_slice(&run.stdout).expect("a report");
    report["checks"]["design"].clone()
}

#[test]
fn design_facts_stay_what_they_were() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; design facts not compared");
        return;
    };
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript-design/cases.json");
    let cases: Vec<Value> = serde_json::from_slice(&std::fs::read(cases).expect("the cases")).expect("json");
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-design-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let folder = folder.canonicalize().expect("a real folder");
    let threads = std::thread::available_parallelism().map_or(1, |threads| threads.get().min(4));
    std::thread::scope(|scope| {
        for first in 0..threads {
            let (compiler, cases, folder) = (&compiler, &cases, &folder);
            scope.spawn(move || {
                for (index, case) in cases.iter().enumerate().skip(first).step_by(threads) {
                    let root = folder.join(index.to_string());
                    let found = facts(compiler, &root, case["files"].as_object().expect("files"));
                    assert_eq!(found["types"], case["types"], "{}", case["name"]);
                    assert_eq!(found["callables"], case["callables"], "{}", case["name"]);
                }
            });
        }
    });
    std::fs::remove_dir_all(&folder).expect("remove");
}
