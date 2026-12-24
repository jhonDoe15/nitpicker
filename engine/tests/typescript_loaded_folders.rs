use serde_json::Value;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

const FOLDER: [&str; 7] = [
    "src/jobs/clean.ts",
    "src/jobs/mail.js",
    "src/jobs/types.d.ts",
    "src/jobs/report/index.ts",
    "src/jobs/report/part.ts",
    "src/jobs/report/deep/inner.ts",
    "src/other/lost.ts",
];
const DIRECT: [&str; 3] = ["src/jobs/clean.ts", "src/jobs/mail.js", "src/jobs/report/index.ts"];
const DEEP: [&str; 5] = [
    "src/jobs/clean.ts",
    "src/jobs/mail.js",
    "src/jobs/report/deep/inner.ts",
    "src/jobs/report/index.ts",
    "src/jobs/report/part.ts",
];
const NODE: &str = "import fs from 'node:fs';\nimport path from 'node:path';\n";
const COMMON: &str = "const fs = require('fs');\nconst path = require('path');\n";

fn loaded(files: &[(&str, &str)]) -> Vec<(String, Vec<String>)> {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!("nitpicker-engine-loaded-{}-{run}", std::process::id()));
    let project = work.join("project");
    let blank = FOLDER.iter().map(|file| (*file, "export const value = 1;\n"));
    for (file, text) in blank.chain(files.iter().copied()) {
        let path = project.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).chain(FOLDER).collect();
    let (list, out) = (work.join("files.txt"), work.join("loaded.json"));
    std::fs::write(&list, names.join("\n")).expect("file list");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.args(["typescript-loaded-folders", "--out"]).arg(&out);
    command.arg("--project").arg(&project).arg("--files").arg(&list);
    assert!(command.status().expect("engine runs").success());
    let answer: Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    let text = |value: &Value| value.as_str().expect("text").to_string();
    let rows = answer["loaded"].as_array().expect("rows").iter();
    rows.map(|row| (text(&row["by"]), row["files"].as_array().expect("files").iter().map(text).collect())).collect()
}

fn by_main(files: &[(&str, &str)]) -> Vec<String> {
    loaded(files).into_iter().find(|(by, _)| by.starts_with("src/main")).map(|(_, files)| files).unwrap_or_default()
}

fn check(cases: &[(&str, &str)], head: &str, main: &str, expected: &[&str]) {
    for (form, code) in cases {
        assert_eq!(by_main(&[(main, &format!("{head}{code}\n"))]), expected, "{form}");
    }
}

#[test]
fn one_name_in_a_fixed_folder_loads_its_files_and_the_index_of_its_folders() {
    let cases = [
        ("template", "await import(`./jobs/${name}.ts`);"),
        ("no extension", "const load = () => import(`./jobs/${name}`);"),
        ("parameter", "export const load = (name) => import(`./jobs/${name}.ts`);"),
        ("sum in the middle", "await import('./jobs/' + name + '.js');"),
        ("folder in a constant", "const JOBS = './jobs'; await import(`${JOBS}/${name}`);"),
        ("folder in an object", "const AT = { jobs: './jobs/' }; await import(AT.jobs + name);"),
        ("file URL", "await import(new URL(`./jobs/${name}.ts`, import.meta.url).href);"),
        ("path of the file", "await import(path.join(path.dirname(fileURLToPath(import.meta.url)), 'jobs', name));"),
        ("text before a URL", "await import(`file://${path.join(import.meta.dirname, 'jobs', name)}`);"),
        ("function of path", "await import(pathToFileURL(path.resolve(import.meta.dirname, 'jobs', name)).href);"),
        ("working folder", "await import(path.join(process.cwd(), 'src/jobs', name));"),
        ("relative resolve", "await import(path.resolve('src', 'jobs', name));"),
        ("assigned later", "let at; if (flag) { at = other(); } else { at = './jobs/'; } await import(at + name);"),
        ("choice of two", "await import((flag ? './jobs/' : './none/') + name);"),
        ("createRequire", "const load = createRequire(import.meta.url); load(`./jobs/${name}`);"),
    ];
    check(&cases, NODE, "src/main.ts", &DIRECT);
}

#[test]
fn a_name_that_starts_in_the_fixed_part_or_holds_folders_loads_deeper_files_too() {
    let deeper = [
        ("two names", "await import(`./jobs/${group}/${name}.ts`);"),
        ("walk", "for (const f of fs.readdirSync(D, { recursive: true })) await import(path.join(D, f));"),
        ("deep glob", "for (const f of globSync('src/jobs/**/*.ts')) await import(path.resolve(f));"),
    ];
    let head = format!("import {{ globSync }} from 'glob';\n{NODE}const D = path.join(import.meta.dirname, 'jobs');\n");
    check(&deeper, &head, "src/main.ts", &DEEP);
    let started = [("prefix", "await import(`./jobs/re${name}.ts`);")];
    let report = ["src/jobs/report/deep/inner.ts", "src/jobs/report/index.ts", "src/jobs/report/part.ts"];
    check(&started, "", "src/main.ts", &report);
}

#[test]
fn names_that_the_code_reads_from_a_folder_load_it() {
    let cases = [
        ("forEach", "fs.readdirSync(D).forEach((file) => { require(path.join(D, file)); });"),
        ("function callback", "fs.readdirSync(D).filter(ok).map(function (file) { return require(D + '/' + file); });"),
        (
            "callback of readdir",
            "fs.readdir(D, (error, files) => files.forEach((file) => require(path.join(D, file))));",
        ),
        ("entries", "for (const e of fs.readdirSync(D, { withFileTypes: true })) require(path.join(D, e.name));"),
        ("mapped first", "fs.readdirSync(D).map((file) => path.join(D, file)).forEach((file) => require(file));"),
        ("require handed on", "fs.readdirSync(D).map((file) => path.join(D, file)).forEach(require);"),
        ("glob", "require('fast-glob').sync('*.js', { cwd: D, absolute: true }).map((file) => require(file));"),
        ("glob text", "require('glob').sync(path.join(D, '*.js')).forEach((file) => { require(file); });"),
    ];
    check(&cases, &format!("{COMMON}const D = path.join(__dirname, 'jobs');\n"), "src/main.js", &DIRECT);
}

#[test]
fn a_module_that_loads_its_own_folder_does_not_load_itself() {
    let index = format!("{COMMON}fs.readdirSync(__dirname).forEach((f) => require(path.join(__dirname, f)));\n");
    let found = loaded(&[("src/jobs/index.js", &index)]);
    assert_eq!(found, [("src/jobs/index.js".to_string(), DIRECT.map(String::from).to_vec())]);
}

#[test]
fn a_function_of_the_project_loads_the_folder_that_each_call_gives_it() {
    let body = "for (const f of fs.readdirSync(dir)) { await import(path.join(dir, f)); }";
    let here = "path.join(import.meta.dirname, 'jobs')";
    let cases = [
        (
            "named",
            format!("export async function load(dir) {{ {body} }}"),
            format!("import {{ load }} from './load.ts';\nload({here});"),
        ),
        (
            "renamed",
            format!("const run = async (dir) => {{ {body} }};\nexport {{ run as load }};"),
            format!("import {{ load as all }} from './load.ts';\nall({here});"),
        ),
        (
            "default",
            format!("export default async function (dir) {{ {body} }}"),
            format!("import load from './load.ts';\nload({here});"),
        ),
        (
            "whole module",
            format!("export const load = async (dir) => {{ {body} }};"),
            format!("import * as at from './load.ts';\nat.load({here});"),
        ),
        (
            "object",
            format!("export async function load({{ from: dir, log }}) {{ {body} }}"),
            format!("import {{ load }} from './load.ts';\nload({{ log, from: {here} }});"),
        ),
        (
            "second parameter",
            format!("export async function load(app, dir) {{ {body} }}"),
            format!("import {{ load }} from './load.ts';\nload(app, {here});"),
        ),
        (
            "relative to the run",
            format!("export async function load(dir) {{ {body} }}"),
            "import { load } from './load.ts';\nload('src/jobs');".to_string(),
        ),
        (
            "relative to the function",
            "export const load = (dir) => import(`${dir}/${name}.ts`);".to_string(),
            "import { load } from './load.ts';\nload('./jobs');".to_string(),
        ),
    ];
    for (form, helper, main) in &cases {
        let files = [("src/load.ts", &*format!("{NODE}{helper}\n")), ("src/main.ts", &*format!("{NODE}{main}\n"))];
        assert_eq!(by_main(&files), DIRECT, "{form}");
    }
}

#[test]
fn a_folder_is_followed_through_several_functions_modules_and_a_walk() {
    let load = format!("{NODE}export async function load(dir) {{ return import(path.join(dir, name)); }}\n");
    let main =
        format!("{NODE}import {{ start }} from './lib/index.ts';\nstart(path.join(import.meta.dirname, 'jobs'));\n");
    let files = [
        ("src/lib/load.ts", load.as_str()),
        ("src/lib/start.ts", "import { load } from './load.ts';\nexport const start = (folder) => load(folder);\n"),
        ("src/lib/index.ts", "export * from './start.ts';\n"),
        ("src/main.ts", main.as_str()),
    ];
    assert_eq!(by_main(&files), DIRECT);
    let walk = format!(
        "{COMMON}function walk(dir) {{\n for (const f of fs.readdirSync(dir)) {{\n const at = path.join(dir, f);\n\
         if (fs.statSync(at).isDirectory()) {{ walk(at); }} else {{ require(at); }}\n }}\n}}\n\
         module.exports = {{ walk }};\n"
    );
    let main = "const { walk } = require('./walk');\nwalk(__dirname + '/jobs');\n";
    assert_eq!(by_main(&[("src/walk.js", walk.as_str()), ("src/main.js", main)]), DEEP);
    let class = format!(
        "{NODE}class Jobs {{\n start() {{ this.all(path.join(import.meta.dirname, 'jobs')); }}\n\
         async all(dir) {{ await import(path.join(dir, name)); }}\n}}\n"
    );
    assert_eq!(by_main(&[("src/main.ts", class.as_str())]), DIRECT);
}

#[test]
fn a_path_alias_of_the_project_names_the_folder() {
    let config = r#"{"compilerOptions":{"paths":{"@/*":["./src/*"]}}}"#;
    let files = [("tsconfig.json", config), ("src/main.ts", "await import(`@/jobs/${name}`);\n")];
    assert_eq!(by_main(&files), DIRECT);
}

#[test]
fn a_folder_that_the_code_does_not_name_or_import_is_not_loaded() {
    let cases = [
        ("name from outside", "await import(name);"),
        ("folder from outside", "await import(path.join(process.argv[2], name));"),
        ("package", "await import(`@acme/jobs/${name}`);"),
        ("fixed file", "await import('./jobs/clean.ts');"),
        ("data files", "await import(`./jobs/${name}.json`);"),
        ("only read", "for (const f of fs.readdirSync('src/jobs')) fs.readFileSync(path.join('src/jobs', f));"),
        ("working folder itself", "await import(path.join(process.cwd(), name));"),
        ("changed later", "let at = './jobs/'; at += other(); await import(at + name);"),
        ("own require", "const run = (require) => require(`./jobs/${name}`);"),
        ("comment", "// await import(`./jobs/${name}`);"),
    ];
    check(&cases, NODE, "src/main.ts", &[]);
}

#[test]
fn the_folders_and_the_config_of_sequelizerc_are_loaded() {
    let config = "const path = require('path');\nmodule.exports = {\n 'config': path.resolve('src/other', 'lost.ts'),\n\
                  'migrations-path': path.resolve(__dirname, 'src', 'jobs'),\n 'models-path': './src/none',\n};\n";
    let mut expected: Vec<String> = DIRECT.map(String::from).to_vec();
    expected.push("src/other/lost.ts".to_string());
    assert_eq!(loaded(&[(".sequelizerc", config)]), [(".sequelizerc".to_string(), expected)]);
    let found = loaded(&[(".sequelizerc", r#"{ "seeders-path": "src/jobs", "url": "src/other" }"#)]);
    assert_eq!(found, [(".sequelizerc".to_string(), DIRECT.map(String::from).to_vec())]);
    assert_eq!(loaded(&[(".sequelizerc", "module.exports = {")]), []);
}
