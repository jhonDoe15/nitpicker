mod loaded_support;

use loaded_support::{DIRECT, NODE, by_main, check};

const BODY: &str = "{ for (const f of fs.readdirSync(dir)) { await import(path.join(dir, f)); } }";
const HERE: &str = "path.join(import.meta.dirname, 'jobs')";

fn loads(helper: &str, main: &str, others: &[(&str, &str)]) -> Vec<String> {
    let helper = format!("{NODE}{}\n", helper.replace("BODY", BODY));
    let main = format!("{NODE}{}\n", main.replace("HERE", HERE));
    let mut files = vec![("src/load.ts", helper.as_str()), ("src/main.ts", main.as_str())];
    files.extend(others);
    by_main(&files)
}

#[test]
fn a_helper_is_known_under_the_name_that_another_module_gives_it() {
    let named = "export async function load(dir) BODY";
    let cases = [
        ("renamed", named, "export { load as go } from './load.ts';\n"),
        (
            "renamed after an import",
            named,
            "import { load as l } from './load.ts';\nexport { l as go };\n",
        ),
        (
            "whole module",
            named,
            "import * as all from './load.ts';\nexport const go = all.load;\n",
        ),
        (
            "default",
            "export default async function (dir) BODY",
            "export { default as go } from './load.ts';\n",
        ),
        (
            "object",
            named,
            "import { load } from './load.ts';\nmodule.exports = { go: load };\n",
        ),
        ("required", named, "exports.go = require('./load.ts').load;\n"),
    ];
    for (form, helper, barrel) in cases {
        let main = "import { go } from './barrel.ts';\ngo(HERE);";
        assert_eq!(loads(helper, main, &[("src/barrel.ts", barrel)]), DIRECT, "{form}");
    }
    let twice = [
        ("src/first.ts", "export { load as one } from './load.ts';\n"),
        ("src/second.ts", "export { one as go } from './first.ts';\n"),
    ];
    assert_eq!(
        loads(named, "import { go } from './second.ts';\ngo(HERE);", &twice),
        DIRECT
    );
    let default = [(
        "src/start.ts",
        "import { load } from './load.ts';\nexport default load;\n",
    )];
    assert_eq!(
        loads(named, "import go from './start.ts';\ngo(HERE);", &default),
        DIRECT
    );
    let other = [(
        "src/barrel.ts",
        "export { load as go, none as other } from './load.ts';\n",
    )];
    assert_eq!(
        loads(named, "import { other } from './barrel.ts';\nother(HERE);", &other),
        [""; 0]
    );
}

#[test]
fn a_method_loads_the_folder_that_each_call_gives_it() {
    let cases = [
        (
            "static",
            "export class Jobs { static async all(dir) BODY }",
            "import { Jobs } from './load.ts';\nJobs.all(HERE);",
        ),
        (
            "of a new object",
            "export class Jobs { async all(dir) BODY }",
            "import { Jobs } from './load.ts';\nnew Jobs().all(HERE);",
        ),
        (
            "of an object in a constant",
            "export class Jobs { async all(dir) BODY }",
            "import { Jobs } from './load.ts';\nconst jobs = new Jobs();\njobs.all(HERE);",
        ),
        (
            "field",
            "export class Jobs { all = async (dir) => BODY }",
            "import { Jobs } from './load.ts';\nnew Jobs().all(HERE);",
        ),
        (
            "default",
            "export default class { async all(dir) BODY }",
            "import Jobs from './load.ts';\nnew Jobs().all(HERE);",
        ),
        (
            "of an exported object",
            "class Jobs { async all(dir) BODY }\nexport const jobs = new Jobs();",
            "import { jobs } from './load.ts';\njobs.all(HERE);",
        ),
        (
            "written in an object",
            "export const jobs = { async all(dir) BODY };",
            "import { jobs } from './load.ts';\njobs.all(HERE);",
        ),
        (
            "named in an object",
            "async function run(dir) BODY\nexport const jobs = { all: run };",
            "import { jobs } from './load.ts';\njobs.all(HERE);",
        ),
        (
            "default object",
            "export default { async all(dir) BODY };",
            "import jobs from './load.ts';\njobs.all(HERE);",
        ),
        (
            "of the class above",
            "export class Jobs { async all(dir) BODY }",
            "import { Jobs } from './load.ts';\nclass Mine extends Jobs { start() { this.all(HERE); } }",
        ),
    ];
    for (form, helper, main) in cases {
        assert_eq!(loads(helper, main, &[]), DIRECT, "{form}");
    }
    let other = "import { Jobs } from './load.ts';\nnew Jobs().none(HERE);\nother.all(HERE);";
    assert_eq!(
        loads("export class Jobs { async all(dir) BODY\n none(dir) {} }", other, &[]),
        [""; 0]
    );
    let same = format!("class Jobs {{ static async all(dir) {BODY} }}\nJobs.all({HERE});");
    check(&[("in one module", same.as_str())], NODE, "src/main.ts", &DIRECT);
}

#[test]
fn a_function_reads_the_folder_from_an_object() {
    let read = "for (const f of fs.readdirSync(options.dir)) { await import(path.join(options.dir, f)); }";
    let helpers = [
        ("property", format!("export async function load(options) {{ {read} }}")),
        (
            "taken apart later",
            format!("export async function load(options) {{ const {{ dir }} = options; {BODY} }}"),
        ),
        (
            "handed on whole",
            format!("async function run(options) {{ {read} }}\nexport const load = (given) => run(given);"),
        ),
        (
            "handed on by name",
            format!(
                "async function run(options) {{ {read} }}\nexport const load = (given) => run({{ dir: given.dir }});"
            ),
        ),
    ];
    let calls = ["load({ dir: HERE });", "const options = { dir: HERE };\nload(options);"];
    for (form, helper) in &helpers {
        for call in calls {
            let main = format!("import {{ load }} from './load.ts';\n{call}");
            assert_eq!(loads(helper, &main, &[]), DIRECT, "{form}: {call}");
        }
    }
    let other = "import { load } from './load.ts';\nload({ from: HERE });";
    assert_eq!(loads(&helpers[0].1, other, &[]), [""; 0]);
}

#[test]
fn a_class_that_keeps_the_folder_loads_it() {
    let run = "async run() { for (const f of fs.readdirSync(this.dir)) { await import(path.join(this.dir, f)); } }";
    let cases = [
        (
            "set in the constructor",
            format!("export class Jobs {{ constructor(dir) {{ this.dir = dir; }}\n{run} }}"),
        ),
        (
            "parameter property",
            format!("export class Jobs {{ constructor(private readonly dir: string) {{}}\n{run} }}"),
        ),
        (
            "private name",
            format!("export class Jobs {{ #dir; constructor(dir) {{ this.#dir = dir; }}\n{run} }}")
                .replace("this.dir", "this.#dir"),
        ),
    ];
    for (form, helper) in &cases {
        let main = "import { Jobs } from './load.ts';\nawait new Jobs(HERE).run();";
        assert_eq!(loads(helper, main, &[]), DIRECT, "{form}");
        let above = "import { Jobs } from './load.ts';\nclass Mine extends Jobs { constructor() { super(HERE); } }";
        assert_eq!(loads(helper, above, &[]), DIRECT, "{form}, from a class below");
    }
    let fixed = format!("class Jobs {{ dir = {HERE};\n{run} }}");
    let shared =
        format!("class Jobs {{ static DIR = {HERE};\nrun(name) {{ return import(path.join(Jobs.DIR, name)); }} }}");
    check(
        &[("field", fixed.as_str()), ("static field", shared.as_str())],
        NODE,
        "src/main.ts",
        &DIRECT,
    );
}

#[test]
fn a_function_that_loads_the_path_it_is_given_loads_a_fixed_file() {
    let main = "import { load } from './load.ts';\nload('./jobs/clean.ts');";
    assert_eq!(
        loads("export const load = (at) => import(at);", main, &[]),
        ["src/jobs/clean.ts"]
    );
}
