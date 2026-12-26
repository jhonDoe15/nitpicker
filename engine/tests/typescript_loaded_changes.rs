mod loaded_support;

use loaded_support::{DIRECT, NODE, by_main, check};
use std::time::{Duration, Instant};

const CLEAN: [&str; 1] = ["src/jobs/clean.ts"];

#[test]
fn a_filter_keeps_data_only_when_each_of_its_answers_asks_for_it() {
    let head = format!("{NODE}const D = path.join(import.meta.dirname, 'jobs');\nconst all = fs.readdirSync(D);\n");
    let load = "for (const f of all.filter(ok)) await import(path.join(D, f));";
    let open = [
        "if (f.endsWith('.ts')) return true; return f.endsWith('.json');",
        "if (f.endsWith('.ts')) { return f !== 'x.ts'; } return f.endsWith('.json');",
        "if (a) { if (b) { return known.has(f); } return f.endsWith('.css'); } return f.endsWith('.json');",
        "switch (kind) { case 'ts': return f.endsWith('.ts'); default: return f.endsWith('.json'); }",
    ];
    for body in open {
        let code = format!("{head}{}\n", load.replace("ok", &format!("(f) => {{ {body} }}")));
        assert_eq!(by_main(&[("src/main.ts", &code)]), DIRECT, "{body}");
    }
    let data = [
        "if (f.startsWith('_')) return false; return f.endsWith('.json');",
        "if (a) { return f.endsWith('.css'); } return f.endsWith('.json');",
        "const own = other.map((x) => { return x; }); return f.endsWith('.json');",
    ];
    for body in data {
        let code = format!("{head}{}\n", load.replace("ok", &format!("(f) => {{ {body} }}")));
        assert_eq!(by_main(&[("src/main.ts", &code)]), [""; 0], "{body}");
    }
}

#[test]
fn a_list_that_changes_later_is_not_complete() {
    let load = "for (const k of kinds) await import(`./jobs/${k}.ts`);";
    let changes = [
        "kinds[1] = process.argv[2];",
        "kinds[kinds.length] = process.argv[2];",
        "kinds.push(process.argv[2]);",
        "kinds.splice(0, 1, process.argv[2]);",
        "kinds.fill(process.argv[2]);",
        "[kinds[0]] = process.argv;",
        "({ a: kinds[0] } = given);",
        "for (kinds[0] of process.argv) run();",
        "kinds[0] += process.argv[2];",
        "kinds[0] ??= process.argv[2];",
        "Object.assign(kinds, process.argv);",
    ];
    for change in changes {
        let code = format!("const kinds = ['clean'];\n{change}\n{load}\n");
        assert_eq!(by_main(&[("src/main.ts", &code)]), DIRECT, "{change}");
    }
    let same = [
        (
            "read",
            "const kinds = ['clean']; run(kinds[0], kinds.length, kinds.includes('x'));",
        ),
        ("cut", "const kinds = ['clean']; kinds.length = 1; delete kinds[0];"),
        ("set to a fixed name", "const kinds = ['none']; kinds[0] = 'clean';"),
        (
            "used as a key",
            "const kinds = ['clean']; other[kinds[0]] = process.argv[2];",
        ),
        (
            "handed on",
            "const kinds = ['clean']; other.kinds = kinds; Object.assign(other, kinds);",
        ),
    ];
    let same = same.map(|(form, code)| (form, format!("{code}\n{load}")));
    let same: Vec<(&str, &str)> = same.iter().map(|(form, code)| (*form, code.as_str())).collect();
    check(&same, "", "src/main.ts", &CLEAN);
}

#[test]
fn an_object_that_changes_later_is_not_complete() {
    let load = "await import(`./jobs/${pick.kind}.ts`);";
    let changes = [
        "pick.kind = process.argv[2];",
        "pick['kind'] = process.argv[2];",
        "pick[key] = process.argv[2];",
        "pick.kind ||= process.argv[2];",
        "({ kind: pick.kind } = given);",
        "Object.assign(pick, given);",
        "function set(name) { pick.kind = name; }",
    ];
    for change in changes {
        let code = format!("const pick = {{ kind: 'clean' }};\n{change}\n{load}\n");
        assert_eq!(by_main(&[("src/main.ts", &code)]), DIRECT, "{change}");
    }
    let entries = [
        ("set", "const all = [{ at: 'clean' }]; all[0].at = process.argv[2];"),
        (
            "pushed",
            "const all = [{ at: 'clean' }]; all.push({ at: process.argv[2] });",
        ),
        (
            "set in a loop",
            "const all = [{ at: 'clean' }]; for (const one of all) { one.at = process.argv[2]; }",
        ),
    ];
    for (form, change) in entries {
        let read = match form {
            "set in a loop" => "for (const one of all) { one.at = given; import(`./jobs/${one.at}.ts`); }",
            _ => "for (const { at } of all) await import(`./jobs/${at}.ts`);",
        };
        assert_eq!(
            by_main(&[("src/main.ts", &format!("{change}\n{read}\n"))]),
            DIRECT,
            "{form}"
        );
    }
    let same = [
        (
            "another property",
            "const pick = { kind: 'clean' }; pick.size = process.argv[2];",
        ),
        (
            "set to a fixed name",
            "const pick = { kind: 'none' }; pick.kind = 'clean';",
        ),
        (
            "another object",
            "const pick = { kind: 'clean' }; other.pick = {}; other.kind = process.argv[2];",
        ),
    ];
    let same = same.map(|(form, code)| (form, format!("{code}\n{load}")));
    let same: Vec<(&str, &str)> = same.iter().map(|(form, code)| (*form, code.as_str())).collect();
    check(&same, "", "src/main.ts", &CLEAN);
}

#[test]
fn a_field_that_is_set_from_outside_is_not_complete() {
    let class = "class Job { kind = 'clean'; run() { return import(`./jobs/${this.kind}.ts`); } }\n";
    let open = [
        (
            "object in a constant",
            "const job = new Job(); job.kind = process.argv[2]; job.run();",
        ),
        (
            "parameter",
            "function start(job: Job, kind: string) { job.kind = kind; job.run(); }",
        ),
    ];
    check(&open, class, "src/main.ts", &DIRECT);
    let fixed = [
        ("only read", "const job = new Job(); run(job.kind);"),
        ("another field", "const job = new Job(); job.size = process.argv[2];"),
    ];
    check(&fixed, class, "src/main.ts", &CLEAN);
    let list = "class Jobs { #all: string[] = []; add(name) {\n\
                this.#all.push(path.join(import.meta.dirname, 'jobs', name)); }\n\
                run() { for (const at of this.#all) import(at); } }";
    check(&[("list in a field", list)], NODE, "src/main.ts", &DIRECT);
}

#[test]
fn an_ambient_require_is_the_one_of_the_run() {
    let cases = [
        (
            "constant",
            "declare const require: NodeRequire;\nrequire('./jobs/' + name);",
        ),
        (
            "webpack",
            "declare const require: { context(at: string, deep: boolean): Loader };\n\
             require.context('./jobs', false);",
        ),
        (
            "function",
            "declare function require(at: string): unknown;\nrequire(`./jobs/${name}`);",
        ),
        ("variable", "declare var require: any;\nrequire(`./jobs/${name}`);"),
        (
            "folder",
            "declare const __dirname: string;\ndeclare const require: any;\nrequire(__dirname + '/jobs/' + name);",
        ),
    ];
    check(&cases, "", "src/main.ts", &DIRECT);
    let own = [(
        "own function",
        "function require(at) { return at; }\nrequire(`./jobs/${name}`);",
    )];
    check(&own, "", "src/main.ts", &[]);
}

#[test]
fn a_field_set_from_itself_in_a_large_class_is_read_in_a_moment() {
    let replaced: String = (0..20)
        .map(|at| format!("r{at}() {{ this.p = this.p.replace('a{at}', 'b'); }}\n"))
        .collect();
    let small: String = (0..3000)
        .map(|at| format!("z{at}(a) {{ return this.z{}(a) + 1; }}\n", at + 1))
        .collect();
    let code = format!(
        "class Jobs {{ constructor(x) {{ this.p = './jobs/' + x; }}\n{replaced}{small}\
         load() {{ return import(this.p); }} }}\n"
    );
    let started = Instant::now();
    assert_eq!(by_main(&[("src/main.ts", &code)]), DIRECT);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
}
