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
    let listed: Vec<&str> = files
        .iter()
        .chain(extra)
        .map(|(file, _)| *file)
        .filter(|file| !callers.contains(file))
        .collect();
    std::fs::write(work.join("files.txt"), listed.join("\n")).expect("files");
    std::fs::write(work.join("callers.txt"), callers.join("\n")).expect("callers");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "call-sites",
            "--out",
            "out.json",
            "--project",
            "lib",
            "--files",
            "files.txt",
        ])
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
    for call in [
        "useX.bind(null, 3)().b",
        "useX.call(null, 3).b",
        "useX.apply(null, [3]).b",
    ] {
        let caller = format!("import {{ useX }} from './use-x';\nexport const e = {call};\n");
        assert!(!reported(&[], &[("src/e.ts", &caller)]), "{call}");
    }
    let named = "import { useX } from './use-x';\nexport const e = useX.name;\n";
    assert!(reported(&[], &[("src/e.ts", named)]));
}

fn loads(path: &str) -> bool {
    let caller = format!(
        "const PATH = '../use-x.js';\nconst HERE = path.dirname(fileURLToPath(import.meta.url));\nexport const e = async (name: string) => (await import({path})).useX(9).b;\n"
    );
    !reported(&[], &[("src/pages/e.ts", &caller)])
}

#[test]
fn a_path_built_at_run_time_reaches_what_its_fixed_part_allows() {
    let reaching = [
        "`../${name}.js`",
        "'../' + name",
        "`../use-${name}`",
        "`@/${name}`",
        "`~/src/${name}.ts`",
    ];
    let queries = [
        "'../use-x.js?raw'",
        "`../use-x.js?t=${Date.now()}`",
        "`../${name}.js?raw`",
    ];
    let chosen = [
        "name ? '../use-x.js' : '../c.js'",
        "PATH",
        "`${name}/use-x.js`",
        "`/${name}/use-x`",
    ];
    let built = [
        "new URL('../use-x.js', import.meta.url).href",
        "path.join(import.meta.dirname, '..', 'use-x.js')",
    ];
    let nodes = [
        "join(import.meta.dirname, '../use-x.js')",
        "pathToFileURL(path.join(HERE, '..', 'use-x.js')).href",
        "`${process.cwd()}/src/use-x.js`",
        "new URL('../use-x.js', import.meta.url).toString()",
    ];
    let reaching = [&reaching[..], &queries, &chosen, &built, &nodes].concat();
    for path in reaching {
        assert!(loads(path), "{path}");
    }
    for path in [
        "`./${name}.js`",
        "`../${name}.json`",
        "`../use-y${name}`",
        "`../${name}-y.js`",
        "`node:${name}`",
        "`file://${name}`",
        "`/${name}`",
        "`@scope/${name}`",
        "name",
    ] {
        assert!(!loads(path), "{path}");
    }
}

#[test]
fn a_glob_reaches_what_it_matches() {
    let globs = [
        ("import.meta.glob(['./c.ts', '../use-*.ts'])", true),
        ("import.meta.glob('../{use-x,c}.ts')", true),
        ("import.meta.glob('../@(use-x|c).ts')", true),
        ("require.context('..', true, /use/)", true),
        ("import.meta.glob(['../c*.ts', '!../use-x.ts'])", false),
    ];
    for (glob, open) in globs {
        let caller = format!("export const e = {glob};\n");
        assert_eq!(!reported(&[], &[("src/pages/e.ts", &caller)]), open, "{glob}");
    }
}

#[test]
fn a_caller_outside_the_listed_files_keeps_open_only_what_it_imports() {
    let own = (
        "package.json",
        r#"{"name": "@x/lib", "exports": {"./hooks": {"import": "./dist/use-x.js"}}}"#,
    );
    let barrel = ("src/barrel.ts", "export { useX as z } from './use-x';\n");
    let taking = [
        "import { useX } from '@x/lib/src/use-x';\nexport const e = useX(4).b;\n",
        "import { z } from '../../lib/src/barrel.js';\nexport const e = z(4).b;\n",
        "import { useX } from '@x/lib/hooks';\nexport const e = useX(4).b;\n",
        "import { useX } from '@bundled/use-x';\nexport const e = useX(4).b;\n",
        "const load = createRequire(import.meta.url);\nload('../../lib/src/use-x.js').useX(4).b;\n",
        "import * as all from '../../lib/src/use-x.js';\nregister(all);\n",
        "export * from '../../lib/src/use-x.js';\n",
        "export { useX } from '../../lib/src/use-x.js';\n",
        "import('../../lib/src/use-x.js').then(register);\n",
        "export const e = (name: string) => import(`../../lib/src/${name}.js`);\n",
        "import { useX } from '../../lib/src/use-x.js';\nconst broken = ;\n",
    ];
    for text in taking {
        assert!(
            !reported(&["../app/src/n.ts"], &[own, barrel, ("../app/src/n.ts", text)]),
            "{text}"
        );
    }
    let other = [
        "// useX\nimport { c } from '../../lib/src/c.js';\nexport const useX = c;\n",
        "import { useX } from './use-x.js';\nexport const e = useX(4).b;\n",
        "export const e = (name: string) => import(`./${name}.js`);\n",
    ];
    for text in other {
        assert!(
            reported(&["../app/src/n.ts"], &[own, barrel, ("../app/src/n.ts", text)]),
            "{text}"
        );
    }
    let command = "#!/usr/bin/env node\nimport { useX } from '../src/use-x.js';\nuseX(4).b;\n";
    assert!(!reported(&["bin/cli"], &[("bin/cli", command)]));
    assert!(reported(&["gone.ts"], &[]));
}

#[test]
fn an_inline_script_is_a_caller() {
    let calls = [
        "<body><script type=\"module\">\nimport { useX } from './src/use-x.js';\nuseX(4).b;\n</script></body>",
        "<script>import('/src/use-x.js').then((all) => all.useX(4).b)</script>",
    ];
    for page in calls {
        assert!(!reported(&["index.html"], &[("index.html", page)]), "{page}");
    }
    let template =
        "<?php ?><script type=\"module\">import { useX } from './src/use-x.js';\nuseX(<?= $n ?>).b;</script>";
    assert!(!reported(&["index.php"], &[("index.php", template)]));
    let prose = "<p>useX</p><script type=\"module\" src=\"./src/c.ts\">// useX</script>";
    assert!(reported(&["index.html"], &[("index.html", prose)]));
}
