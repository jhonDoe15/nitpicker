mod loaded_support;

use loaded_support::{COMMON, DEEP, DIRECT, NODE, by_main, check};
use std::time::{Duration, Instant};

const D: &str = "const D = path.join(import.meta.dirname, 'jobs');\n";

#[test]
fn a_variable_set_from_itself_is_read_in_a_moment() {
    let replaced: String = (0..40).map(|at| format!("p = p.replace('a{at}', 'b');\n")).collect();
    let cut: String = (0..40).map(|at| format!("if (flag{at}) p = p.slice(1);\n")).collect();
    let nested: String = (0..60)
        .map(|at| format!("const n{} = n{at} + n{at};\n", at + 1))
        .collect();
    let turned: String = (0..30).map(|at| format!("p = q + r{at}; q = p.trim();\n")).collect();
    let started = Instant::now();
    let cases = [
        (
            "replaced",
            format!("let p = './jobs/' + name;\n{replaced}await import(p);"),
        ),
        (
            "cut in some runs",
            format!("let p = './jobs/' + name;\n{cut}await import(p);"),
        ),
    ];
    for (form, code) in &cases {
        assert_eq!(by_main(&[("src/main.ts", code)]), DIRECT, "{form}");
    }
    let two = format!("let q = './jobs/' + name; let p = q;\n{turned}await import(p);");
    assert_eq!(by_main(&[("src/main.ts", &two)]), DEEP, "of two names");
    let grown = "let p = './jobs'; p = p + '/' + name; await import(p);";
    assert_eq!(by_main(&[("src/main.ts", grown)]), DEEP, "grown from itself");
    let doubled = format!("const n0 = 'jobs/' + name;\n{nested}await import(n60);\nawait import(`./jobs/${{name}}`);");
    assert_eq!(by_main(&[("src/main.ts", &doubled)]), DIRECT, "doubled");
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "took {:?}",
        started.elapsed()
    );
}

#[test]
fn a_path_that_the_code_makes_of_fixed_parts_loads_its_file() {
    let clean = ["src/jobs/clean.ts"];
    let cases = [
        (
            "one of a list",
            "for (const n of ['clean']) await import(`./jobs/${n}.ts`);",
        ),
        ("constant", "const N = 'clean'; await import(`./jobs/${N}.ts`);"),
        (
            "path function",
            "await import(path.join(import.meta.dirname, 'jobs', 'clean.ts'));",
        ),
        ("no ending", "require(path.resolve('src', 'jobs/clean'));"),
        (
            "built file",
            "await import(path.join(import.meta.dirname, 'jobs', 'clean.js'));",
        ),
        (
            "list of paths",
            "for (const at of ['./jobs/clean.ts']) await import(at);",
        ),
        ("list handed to require", "['./jobs/clean'].forEach(require);"),
        (
            "property of a list",
            "for (const { at } of [{ at: './jobs/clean.ts' }]) await import(at);",
        ),
    ];
    check(&cases, NODE, "src/main.ts", &clean);
    let index = [(
        "folder",
        "const at = path.join(import.meta.dirname, 'jobs/report'); require(at);",
    )];
    check(&index, NODE, "src/main.ts", &["src/jobs/report/index.ts"]);
    let none = [
        (
            "missing file",
            "for (const n of ['gone']) await import(`./jobs/${n}.ts`);",
        ),
        (
            "data file",
            "require(path.join(import.meta.dirname, 'jobs', 'clean.json'));",
        ),
        ("package", "for (const n of ['clean']) await import(n);"),
        ("start of a name", "const N = 'cle'; await import(`./jobs/${N}`);"),
    ];
    check(&none, NODE, "src/main.ts", &[]);
}

#[test]
fn a_long_list_of_names_loads_the_folder() {
    let names: Vec<String> = (0..100).map(|at| format!("'job{at}'")).collect();
    let code = format!(
        "for (const n of [{}]) await import(`./jobs/${{n}}.ts`);",
        names.join(", ")
    );
    assert_eq!(by_main(&[("src/main.ts", &code)]), DIRECT);
}

#[test]
fn the_folders_that_a_bundler_loads_are_loaded() {
    let flat = [
        ("vite", "const all = import.meta.glob('./jobs/*.ts');"),
        (
            "vite, eager",
            "const all = import.meta.glob<Job>('./jobs/*.ts', { eager: true });",
        ),
        ("vite, from the root", "const all = import.meta.glob('/src/jobs/*.ts');"),
        (
            "vite, list",
            "const all = import.meta.glob(['./jobs/*.ts', '!**/other/*.ts']);",
        ),
        (
            "vite, braces",
            "const all = import.meta.glob('./{jobs,none}/*.{ts,js}');",
        ),
        (
            "webpack, flat",
            "const all = require.context('./jobs', false, /\\.(ts|js)$/);",
        ),
    ];
    check(&flat, "", "src/main.ts", &DIRECT);
    let deep = [
        ("vite", "const all = import.meta.glob('./jobs/**/*.ts');"),
        ("webpack", "const all = require.context('./jobs', true, /\\.tsx?$/);"),
        ("webpack, by default", "const all = require.context('./jobs');"),
    ];
    check(&deep, "", "src/main.ts", &DEEP);
    let none = [
        ("vite, data", "const all = import.meta.glob('./jobs/*.{png,svg}');"),
        (
            "webpack, data",
            "const all = require.context('./jobs', true, /\\.(png|svg)$/);",
        ),
        ("vite, left out", "const all = import.meta.glob('!./jobs/*.ts');"),
        (
            "another context",
            "const all = canvas.context('./jobs'); require.contextual;",
        ),
        (
            "another glob",
            "const all = tools.glob('./jobs/*.ts'); import.meta.globs;",
        ),
    ];
    check(&none, "", "src/main.ts", &[]);
}

#[test]
fn the_separator_of_path_ends_a_folder() {
    let cases = [
        (
            "member",
            "await import(import.meta.dirname + path.sep + 'jobs' + path.sep + name);",
        ),
        (
            "posix",
            "await import(import.meta.dirname + path.posix.sep + 'jobs' + path.posix.sep + name);",
        ),
        ("name", "await import(`${import.meta.dirname}${sep}jobs${sep}${name}`);"),
    ];
    check(
        &cases,
        &format!("{NODE}import {{ sep }} from 'node:path';\n"),
        "src/main.ts",
        &DIRECT,
    );
    let common = [(
        "required",
        "require(__dirname + require('path').sep + 'jobs' + path.sep + name);",
    )];
    check(&common, COMMON, "src/main.js", &DIRECT);
}

#[test]
fn an_entry_of_a_folder_knows_its_folder() {
    let typed = "{ withFileTypes: true }";
    let direct = [
        (
            "for",
            format!("for (const e of fs.readdirSync(D, {typed})) await import(path.join(e.parentPath, e.name));"),
        ),
        (
            "older name",
            format!("fs.readdirSync(D, {typed}).filter(ok).map((e) => import(path.join(e.path, e.name)));"),
        ),
        (
            "taken apart",
            format!(
                "for (const {{ name, parentPath }} of fs.readdirSync(D, {typed})) import(`${{parentPath}}/${{name}}`);"
            ),
        ),
        (
            "in a constant",
            format!(
                "const all = await readdir(D, {typed}); all.forEach((e) => import(path.join(e.parentPath, e.name)));"
            ),
        ),
        (
            "callback",
            format!("fs.readdir(D, {typed}, (error, all) => all.map((e) => import(path.join(e.parentPath, e.name))));"),
        ),
    ];
    let direct: Vec<(&str, &str)> = direct.iter().map(|(form, code)| (*form, code.as_str())).collect();
    check(&direct, &format!("{NODE}{D}"), "src/main.ts", &DIRECT);
    let deep = "for (const e of fs.readdirSync(D, { withFileTypes: true, recursive: true }))\n\
                await import(path.join(e.parentPath, e.name));";
    check(&[("walk", deep)], &format!("{NODE}{D}"), "src/main.ts", &DEEP);
}

#[test]
fn names_kept_for_an_ending_without_code_load_no_code() {
    let none = [
        (
            "endsWith",
            "for (const f of fs.readdirSync(D).filter((f) => f.endsWith('.json'))) await import(path.join(D, f));",
        ),
        (
            "pattern",
            "fs.readdirSync(D).filter((f) => /\\.json$/.test(f)).forEach((f) => import(path.join(D, f)));",
        ),
        (
            "extname",
            "fs.readdirSync(D).filter((f) => path.extname(f) === '.json').map((f) => import(path.join(D, f)));",
        ),
        (
            "and more",
            "fs.readdirSync(D).filter((f) => ok(f) && f.endsWith('.json')).map((f) => import(path.join(D, f)));",
        ),
        (
            "either",
            "fs.readdirSync(D).filter((f) => { return f.endsWith('.json') || f.endsWith('.css'); })\n\
             .map((f) => import(path.join(D, f)));",
        ),
    ];
    check(&none, &format!("{NODE}{D}"), "src/main.ts", &[]);
    let kept = [
        (
            "code",
            "fs.readdirSync(D).filter((f) => f.endsWith('.ts')).map((f) => import(path.join(D, f)));",
        ),
        (
            "not data",
            "fs.readdirSync(D).filter((f) => !f.endsWith('.json')).map((f) => import(path.join(D, f)));",
        ),
        (
            "data or code",
            "fs.readdirSync(D).filter((f) => f.endsWith('.json') || f.endsWith('.ts')).map((f) => \
             import(path.join(D, f)));",
        ),
        (
            "data or more",
            "fs.readdirSync(D).filter((f) => f.endsWith('.json') || ok(f)).map((f) => import(path.join(D, f)));",
        ),
        (
            "another ending later",
            "fs.readdirSync(D).filter((f) => f.endsWith('.json')).map((f) => \
             import(path.join(D, f.replace('.json', '.js'))));",
        ),
        (
            "ending cut off",
            "fs.readdirSync(D).filter((f) => f.endsWith('.json')).map((f) => import(`./jobs/${f.slice(0, -5)}`));",
        ),
    ];
    check(&kept, &format!("{NODE}{D}"), "src/main.ts", &DIRECT);
}

#[test]
fn paths_collected_in_a_list_or_answered_by_a_function_are_loaded() {
    let direct = [
        (
            "pushed",
            "const all = []; for (const f of fs.readdirSync(D)) all.push(path.join(D, f));\n\
             for (const p of all) await import(p);",
        ),
        (
            "spread",
            "const all = []; all.push(...fs.readdirSync(D).map((f) => path.join(D, f)));\nall.forEach((p) => \
             import(p));",
        ),
        (
            "set",
            "const all = new Set(); fs.readdirSync(D).forEach((f) => all.add(path.join(D, f)));\n\
             for (const p of all) await import(p);",
        ),
        (
            "function",
            "function files() { return fs.readdirSync(D).map((f) => path.join(D, f)); }\n\
             for (const p of files()) await import(p);",
        ),
        (
            "async arrow",
            "const files = async () => (await readdir(D)).map((f) => path.join(D, f));\n\
             for (const p of await files()) await import(p);",
        ),
        (
            "of its parameter",
            "const files = (dir) => { if (!dir) { return []; } return fs.readdirSync(dir).map((f) => \
             path.join(dir, f)); };\nfor (const p of files(D)) await import(p);",
        ),
        (
            "of one name",
            "const at = (name) => path.join(D, name);\nawait import(at(process.argv[2]));",
        ),
        (
            "named callback",
            "const at = (name) => path.join(D, name);\nfs.readdirSync(D).map(at).forEach((p) => import(p));",
        ),
        (
            "generator",
            "function* files(dir) { for (const f of fs.readdirSync(dir)) yield path.join(dir, f); }\n\
             for (const p of files(D)) await import(p);",
        ),
        (
            "method",
            "class Jobs { at(name) { return path.join(D, name); }\nrun(name) { return import(this.at(name)); } }",
        ),
    ];
    check(&direct, &format!("{NODE}{D}"), "src/main.ts", &DIRECT);
    let deep = [
        (
            "walk that answers",
            "function walk(dir) { return fs.readdirSync(dir).flatMap((f) => {\nconst at = path.join(dir, f);\n\
             if (fs.statSync(at).isDirectory()) { return walk(at); }\nreturn at; }); }\n\
              for (const p of walk(D)) await import(p);",
        ),
        (
            "walk that collects",
            "function walk(dir, out = []) { for (const f of fs.readdirSync(dir)) {\nconst at = path.join(dir, f);\n\
             if (fs.statSync(at).isDirectory()) { walk(at, out); } else { out.push(at); } }\nreturn out; }\n\
             for (const p of walk(D)) await import(p);",
        ),
    ];
    check(&deep, &format!("{NODE}{D}"), "src/main.ts", &DEEP);
}
