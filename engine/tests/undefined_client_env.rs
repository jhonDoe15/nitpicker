use std::path::PathBuf;
use std::process::Command;

const NEXT: (&str, &str) = (
    "package.json",
    r#"{"dependencies":{"next":"16.0.0"},"scripts":{"dev":"next dev"}}"#,
);
const HELPER: &str = "function read(name: string) { return process.env[name]; }
export const api = { url: () => read('NEXT_PUBLIC_API'), other: () => read('NEXT_PUBLIC_OTHER') };
export const key = read('NEXT_PUBLIC_KEY');
export const size = 3;
";

/// `file:line name` of each finding.
fn reported(case: &str, files: &[(&str, &str)]) -> Vec<String> {
    let output = answered(case, files);
    assert_eq!(output["handBacks"], serde_json::json!([]));
    let findings = output["findings"].as_array().expect("findings");
    let text = |row: &serde_json::Value| {
        let message = row["message"].as_str().expect("message");
        let name = message
            .split('`')
            .find(|part| part.chars().any(|letter| letter == '_') || *part == "PORT");
        format!(
            "{}:{} {}",
            row["file"].as_str().expect("file"),
            row["line"],
            name.expect("name")
        )
    };
    findings.iter().map(text).collect()
}

fn answered(case: &str, files: &[(&str, &str)]) -> serde_json::Value {
    let root: PathBuf = std::env::temp_dir().join(format!("np-client-env-{}-{case}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    std::fs::write(root.join("files.txt"), names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["undefined-client-env", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let output = std::fs::read_to_string(root.join("out.json")).expect("output");
    let _ = std::fs::remove_dir_all(&root);
    serde_json::from_str(&output).expect("json")
}

fn client(case: &str, body: &str) -> Vec<String> {
    reported(case, &[NEXT, ("app/view.tsx", &format!("'use client';\n{body}"))])
}

#[test]
fn a_private_variable_in_a_client_module_is_reported() {
    let body = "export const View = () => <a href={`${process.env.API_URL}/x`}>{process.env['APP_NAME'] || 'x'}</a>;";
    assert_eq!(
        client("private", body),
        ["app/view.tsx:2 API_URL", "app/view.tsx:2 APP_NAME"]
    );
}

#[test]
fn a_public_variable_has_to_be_written_out() {
    let body = "const { NEXT_PUBLIC_A, NODE_ENV } = process.env;
const env = process.env;
const { NEXT_PUBLIC_B: b } = env;
const read = (name) => process.env[name];
const first = (...names) => { for (const name of names) { if (process.env[name]) return name; } };
const missing = (names) => names.filter((name) => !process.env[name]);
export const all = [NEXT_PUBLIC_A, b, NODE_ENV, env.NEXT_PUBLIC_C, process.env.NEXT_PUBLIC_D, process.env['NEXT_PUBLIC_E']];
export const read1 = read('NEXT_PUBLIC_F');
export const read2 = first('NEXT_PUBLIC_G', 'NEXT_PUBLIC_H');
export const other = missing(['NEXT_PUBLIC_I']), label = String('NEXT_PUBLIC_J');
export const flag = (name) => process.env[`NEXT_PUBLIC_${name}`];";
    let found = client("public", body);
    let expected = [
        "app/view.tsx:2 NEXT_PUBLIC_A",
        "app/view.tsx:4 NEXT_PUBLIC_B",
        "app/view.tsx:9 NEXT_PUBLIC_F",
        "app/view.tsx:10 NEXT_PUBLIC_G",
        "app/view.tsx:12 NEXT_PUBLIC_",
    ];
    assert_eq!(found, expected);
}

#[test]
fn process_env_handed_on_whole_is_reported_when_public_names_are_wanted_from_it() {
    let schema = "import { z } from 'zod';\nconst schema = z.object({ NEXT_PUBLIC_API: z.string() });\n";
    let whole = format!("{schema}export const env = schema.parse(process.env);");
    let listed =
        format!("{schema}export const env = schema.parse({{ NEXT_PUBLIC_API: process.env.NEXT_PUBLIC_API }});");
    assert_eq!(client("whole", &whole), ["app/view.tsx:4 NEXT_PUBLIC_API"]);
    assert!(client("listed", &listed).is_empty());
    assert!(client("unnamed", "export const all = Object.keys(process.env);").is_empty());
}

#[test]
fn a_helper_module_is_followed_only_into_what_the_client_uses() {
    let view = |import: &str, used: &str| {
        format!("'use client';\nimport {import} from '../lib';\nexport const v = () => {used};")
    };
    let run = |case: &str, import: &str, used: &str| {
        let barrel = (
            "lib/index.ts",
            "export * from './env';\nexport { key as renamed } from './env';",
        );
        reported(
            case,
            &[
                NEXT,
                barrel,
                ("lib/env.ts", HELPER),
                ("app/view.tsx", &view(import, used)),
            ],
        )
    };
    assert_eq!(run("member", "{ api }", "api.url()"), ["lib/env.ts:2 NEXT_PUBLIC_API"]);
    assert_eq!(
        run("renamed", "{ renamed }", "renamed"),
        ["lib/env.ts:3 NEXT_PUBLIC_KEY"]
    );
    assert_eq!(
        run("namespace", "* as lib", "lib.key"),
        ["lib/env.ts:3 NEXT_PUBLIC_KEY"]
    );
    assert_eq!(
        run("type", "{ api }", "null as unknown as typeof api"),
        Vec::<String>::new()
    );
    assert_eq!(run("unused", "{ size }", "size"), Vec::<String>::new());
}

#[test]
fn a_name_handed_to_an_imported_helper_is_reported_at_the_call() {
    let helper =
        "export function need(name: string) { return get(name); }\nconst get = (key: string) => process.env[key];";
    let view = "'use client';\nimport { need } from '../env';\nexport const url = need('NEXT_PUBLIC_API');";
    assert_eq!(
        reported("handed", &[NEXT, ("env.ts", helper), ("app/view.tsx", view)]),
        ["app/view.tsx:3 NEXT_PUBLIC_API"]
    );
}

#[test]
fn a_private_read_with_another_value_for_the_browser_is_left_alone_in_a_shared_module() {
    let shared = "export const url = () => process.env.API_URL ?? 'https://api.example.com';
export const base = () => { if (process.env.HOST_URL) return process.env.HOST_URL; return ''; };
export const config = make({ secret: process.env.SECRET_KEY });
export const listed = { one: 1, secret: process.env.OTHER_KEY };
export const token = process.env.API_TOKEN || '';
export const level = () => process.env.LOG_LEVEL;";
    let view = "'use client';\nimport { url, base, config, listed, token, level } from '../shared';\nexport const v = [url(), base(), config, listed, token, level()];";
    let found = reported("shared", &[NEXT, ("shared.ts", shared), ("app/view.tsx", view)]);
    assert_eq!(found, ["shared.ts:2 HOST_URL", "shared.ts:5 API_TOKEN"]);
}

#[test]
fn the_default_of_a_shared_functions_parameter_is_left_to_the_caller() {
    let shared = "const domain = () => process.env.SHARED_DOMAIN;
export const host = (shared = domain(), port = process.env.HOST_PORT) => `${shared}:${port}:${process.env.HOST_NAME}`;";
    let view = "'use client';\nimport { host } from '../shared';\nexport const v = (domain) => host(domain, 1);";
    let found = reported("defaults", &[NEXT, ("shared.ts", shared), ("app/view.tsx", view)]);
    assert_eq!(found, ["shared.ts:2 HOST_NAME"]);
}

#[test]
fn code_that_only_the_server_runs_is_left_alone() {
    let body = "const isServer = typeof window === 'undefined';
export const a = () => { if (typeof window !== 'undefined') return ''; return process.env.API_A; };
export const b = () => { if (isServer) { return process.env.API_B; } };
export const c = isServer ? process.env.API_C : '/api';
export const d = typeof window === 'undefined' && process.env.API_D;
export const e = !isServer ? '/api' : process.env.API_E;
export const f = process.env.API_F ?? process.env.NEXT_PUBLIC_F;
export async function g() { 'use server'; return process.env.API_G; }
export const h = () => { if (!isServer) { return process.env.API_H; } };
export const i = () => { if (typeof window !== 'undefined' && ready) return ''; return process.env.API_I; };";
    assert_eq!(
        client("server", body),
        ["app/view.tsx:10 API_H", "app/view.tsx:11 API_I"]
    );
}

#[test]
fn server_modules_and_server_code_are_left_alone() {
    let action = "'use server';\nexport const save = async () => fetch(process.env.API_URL);";
    let only = "import 'server-only';\nexport const db = process.env.DATABASE_URL;";
    let page = "export default () => process.env.API_URL;";
    let view =
        "'use client';\nimport { save } from '../action';\nimport { db } from '../db';\nexport const v = [save, db];";
    let files = [
        NEXT,
        ("action.ts", action),
        ("db.ts", only),
        ("app/page.tsx", page),
        ("app/view.tsx", view),
    ];
    assert!(reported("modules", &files).is_empty());
}

#[test]
fn names_the_next_config_puts_into_browser_code_are_left_alone() {
    let view = (
        "app/view.tsx",
        "'use client';\nexport const v = [process.env.API_URL, process.env.MODE_X];",
    );
    let named = (
        "next.config.js",
        "module.exports = { distDir: process.env.MODE_X, env: { API_URL: process.env.API_URL } };",
    );
    assert_eq!(reported("config", &[NEXT, named, view]), ["app/view.tsx:2 MODE_X"]);
    let spread = ("next.config.js", "module.exports = { env: { ...loaded } };");
    assert!(reported("spread", &[NEXT, spread, view]).is_empty());
}

#[test]
fn a_page_of_the_pages_router_runs_in_the_browser_without_its_server_functions() {
    let page = "import { get } from '../lib';
export const getServerSideProps = async () => ({ props: { x: process.env.API_A } });
export default function Page({ x }) { return <p>{process.env.API_B}{get()}</p>; }";
    let files = [
        NEXT,
        ("pages/index.tsx", page),
        ("lib.ts", "export const get = () => process.env.API_C;"),
        ("pages/api/x.ts", "export default () => process.env.API_D;"),
        ("pages/_document.tsx", "export default () => process.env.API_E;"),
    ];
    assert_eq!(reported("pages", &files), ["lib.ts:1 API_C", "pages/index.tsx:3 API_B"]);
}

#[test]
fn vite_needs_its_prefix() {
    let code = "export const v = [import.meta.env.API_URL, import.meta.env.VITE_API, import.meta.env.MODE, import.meta.env.PROD];";
    let manifest = ("package.json", r#"{"devDependencies":{"vite":"7.0.0"}}"#);
    let config = ("vite.config.ts", "export default {};");
    assert_eq!(
        reported("vite", &[manifest, config, ("src/a.ts", code)]),
        ["src/a.ts:1 API_URL"]
    );
    let prefixed = ("vite.config.ts", "export default { envPrefix: 'API_' };");
    assert_eq!(
        reported("prefixed", &[manifest, prefixed, ("src/a.ts", code)]),
        ["src/a.ts:1 VITE_API"]
    );
    let astro = ("package.json", r#"{"dependencies":{"astro":"5.0.0"}}"#);
    assert!(reported("astro", &[astro, config, ("src/a.ts", code)]).is_empty());
}

#[test]
fn other_packages_tests_and_libraries_are_left_alone() {
    let code = "'use client';\nexport const v = process.env.API_URL;";
    let library = ("package.json", r#"{"peerDependencies":{"next":"16.0.0"}}"#);
    assert!(reported("library", &[library, ("src/a.tsx", code)]).is_empty());
    assert!(reported("test", &[NEXT, ("app/a.test.tsx", code), ("app/a.stories.tsx", code)]).is_empty());
}

fn silent(cases: &[(&str, &str)]) {
    for (case, body) in cases {
        assert_eq!(client(case, body), Vec::<String>::new(), "{case}");
    }
}

#[test]
fn tests_that_only_the_server_passes_are_recognised() {
    silent(&[
        (
            "location",
            "export const f = () => { if (typeof window !== 'undefined' && window.location) return ''; return process.env.A_X; };",
        ),
        (
            "object",
            "export const f = () => { if (typeof window === 'object') return ''; return process.env.A_X; };",
        ),
        (
            "held",
            "export const f = () => { const w = typeof window !== 'undefined' ? window : undefined; if (w) return ''; return process.env.A_X; };",
        ),
        (
            "branches",
            "export const f = (a) => { if (typeof window !== 'undefined') { if (a) { return 1; } else { return 2; } } return process.env.A_X; };",
        ),
        (
            "attempt",
            "export const f = () => { if (typeof window !== 'undefined') { try { return g(); } catch { return 2; } } return process.env.A_X; };",
        ),
        (
            "runtime",
            "export const f = () => { if (process.env.NEXT_RUNTIME === 'nodejs') return process.env.A_X; };",
        ),
        (
            "node",
            "export const f = () => { if (process.versions?.node) return process.env.A_X; };",
        ),
        (
            "mock",
            "export const f = () => { if (process.env.NODE_ENV === 'test') return process.env.A_X; };",
        ),
        (
            "false",
            "import { isBrowser } from './b'; export const f = () => { if (isBrowser === false) return process.env.A_X; };",
        ),
        (
            "imported",
            "import { inBrowser } from './b'; export const f = () => { if (inBrowser) return ''; return process.env.A_X; };",
        ),
        (
            "replaced",
            "let url = process.env.A_X; if (typeof window !== 'undefined') url = '/api'; export const f = url;",
        ),
        (
            "swapped",
            "let env = process.env; if (typeof window !== 'undefined') env = window.__ENV; export const f = env.A_X;",
        ),
    ]);
    let production = "export const f = () => { if (process.env.NODE_ENV !== 'test') return process.env.A_X; };";
    assert_eq!(client("production", production), ["app/view.tsx:2 A_X"]);
}

#[test]
fn a_lookup_helper_that_serves_the_browser_itself_is_left_alone() {
    let call = "export const url = read('NEXT_PUBLIC_API');";
    let helpers = [
        ("window", "const read = (k) => window.__ENV?.[k] ?? process.env[k];"),
        (
            "branch",
            "function read(k) { if (typeof window !== 'undefined' && window.__ENV) return window.__ENV[k]; return process.env[k]; }",
        ),
        (
            "map",
            "const known = { NEXT_PUBLIC_API: process.env.NEXT_PUBLIC_API };\nconst read = (k) => { const v = known[k]; return v ? v : process.env[k]; };",
        ),
        ("second", "const read = (k) => known(k) ?? process.env[k];"),
        ("write", "const read = (k) => { process.env[k] = 'x'; };"),
    ];
    for (case, helper) in helpers {
        silent(&[(case, &format!("{helper}\n{call}"))]);
    }
    let elsewhere = "export const other = process.env.NEXT_PUBLIC_API;\nconst read = (k) => process.env[k];";
    assert_eq!(
        client("elsewhere", &format!("{elsewhere}\n{call}")),
        ["app/view.tsx:4 NEXT_PUBLIC_API"]
    );
}

#[test]
fn a_public_variable_that_was_asked_first_serves_the_browser() {
    let shared = "export const url = () => { if (process.env.NEXT_PUBLIC_URL) return process.env.NEXT_PUBLIC_URL; if (process.env.VERCEL_URL) return process.env.VERCEL_URL; return ''; };
export const base = (own) => (own ? '/api' : process.env.API_BASE);
export const settings = () => ({ url: process.env.NEXT_PUBLIC_URL, secret: process.env.SECRET_KEY });
export const keys = () => make({ runtimeEnv: { TOKEN_X: process.env.TOKEN_X } });
export const get = (req) => { if (req) return process.env.API_URL; return '/api'; };";
    let view = "'use client';\nimport { url, base, settings, keys, get } from '../shared';\nexport const v = () => [url(), base(), settings().url, keys(), get()];";
    assert_eq!(
        reported("asked-first", &[NEXT, ("shared.ts", shared), ("app/view.tsx", view)]),
        ["shared.ts:2 API_BASE"]
    );
    silent(&[
        (
            "held-public",
            "const pub = process.env.NEXT_PUBLIC_A; export const url = pub ?? process.env.APP_A;",
        ),
        (
            "both-missing",
            "if (!process.env.NEXT_PUBLIC_A && !process.env.APP_A) throw new Error('x');",
        ),
    ]);
}

#[test]
fn a_config_that_defines_or_inherits_variables_is_respected() {
    let next = |case: &str, config: &str| {
        reported(
            case,
            &[
                NEXT,
                ("next.config.js", config),
                (
                    "app/view.tsx",
                    "'use client';\nexport const v = process.env.APP_VERSION;",
                ),
            ],
        )
    };
    assert!(
        next(
            "compiler",
            "module.exports = { compiler: { define: { 'process.env.APP_VERSION': '1' } } };"
        )
        .is_empty()
    );
    assert!(next("base", "const base = require('./base');\nmodule.exports = { ...base };").is_empty());
    assert!(next("assigned", "nextConfig.env = require('./env');").is_empty());
    assert!(next("nested", "module.exports = { env: { A: `${x}`, ...rest } };").is_empty());
    assert_eq!(
        next("read", "module.exports = { distDir: process.env.APP_VERSION };"),
        ["app/view.tsx:2 APP_VERSION"]
    );
    let manifest = ("package.json", r#"{"devDependencies":{"vite":"7.0.0"}}"#);
    for (case, config) in [
        (
            "defined",
            "export default { define: { 'import.meta.env.APP_VERSION': JSON.stringify(v) } };",
        ),
        (
            "merged",
            "import base from './base';\nexport default mergeConfig(base, {});",
        ),
    ] {
        let code = ("src/a.ts", "export const v = import.meta.env.APP_VERSION;");
        assert!(
            reported(case, &[manifest, ("vite.config.ts", config), code]).is_empty(),
            "{case}"
        );
    }
}

#[test]
fn only_files_that_the_pages_router_serves_are_pages() {
    let private = "export default () => process.env.API_URL;";
    let run = |case: &str, files: &[(&str, &str)]| reported(case, &[&[NEXT], files].concat());
    let both = "'use client';\nexport const getServerSideProps = async () => ({ props: { x: process.env.API_A } });\nexport default () => process.env.API_B;";
    assert_eq!(run("directive", &[("pages/a.tsx", both)]), ["pages/a.tsx:3 API_B"]);
    let extensions = ("next.config.js", "module.exports = { pageExtensions: ['page.tsx'] };");
    let found = run(
        "extensions",
        &[extensions, ("pages/a.page.tsx", private), ("pages/load.tsx", private)],
    );
    assert_eq!(found, ["pages/a.page.tsx:1 API_URL"]);
    assert!(run("route", &[("pages/api.ts", private)]).is_empty());
    assert!(
        run(
            "layers",
            &[("src/pages/home.tsx", private), ("app/page.tsx", "export default 1;")]
        )
        .is_empty()
    );
    let class = "// no use client\nclass Page extends React.Component { render() { return process.env.API_URL; } }\nexport default Page;";
    assert_eq!(
        run("class", &[("src/pages/a.tsx", class)]),
        ["src/pages/a.tsx:2 API_URL"]
    );
}

#[test]
fn values_that_name_each_other_end() {
    let lib = "export var { a } = b;\nvar { b } = a;\nexport const x = process.env.API_URL;";
    let view = "'use client';\nimport { a, x } from '../lib';\nexport const v = [a, x];";
    assert_eq!(
        reported("circle", &[NEXT, ("lib.ts", lib), ("app/view.tsx", view)]),
        ["lib.ts:3 API_URL"]
    );
}

#[test]
fn a_module_that_cannot_be_read_is_handed_back() {
    let view = "'use client';\nimport { a } from '../lib';\nexport const v = [a, process.env.API_URL];";
    let output = answered(
        "broken",
        &[NEXT, ("lib.ts", "export const a = ;"), ("app/view.tsx", view)],
    );
    assert_eq!(output["handBacks"][0]["file"], "lib.ts");
    assert_eq!(output["findings"][0]["line"], 3);
}

#[test]
fn the_message_names_the_client_module_and_the_way_out() {
    let view = "'use client';\nimport { a } from '../lib';\nexport const v = a;";
    let message = |case: &str, lib: &str| {
        let output = answered(case, &[NEXT, ("lib.ts", lib), ("app/view.tsx", view)]);
        output["findings"][0]["message"].as_str().expect("message").to_string()
    };
    let private = message("say-private", "export const a = process.env.API_URL;");
    assert!(
        private.contains("through `app/view.tsx`") && private.contains("`NEXT_PUBLIC_API_URL`"),
        "{private}"
    );
    let taken = message("say-taken", "export const { NEXT_PUBLIC_A: a } = process.env;");
    assert!(taken.contains("Write `process.env.NEXT_PUBLIC_A`"), "{taken}");
    let joined = message("say-joined", "export const a = process.env[`NEXT_PUBLIC_${name}`];");
    assert!(joined.contains("starts with `NEXT_PUBLIC_`"), "{joined}");
}
