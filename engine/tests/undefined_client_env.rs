use std::path::PathBuf;
use std::process::Command;

const NEXT: (&str, &str) = ("package.json", r#"{"dependencies":{"next":"16.0.0"}}"#);
const HELPER: &str = "function read(name: string) { return process.env[name]; }
export const api = { url: () => read('NEXT_PUBLIC_API'), secret: () => read('SECRET') };
export const key = read('NEXT_PUBLIC_KEY');
";

/// `file:line name` of each finding.
fn reported(case: &str, files: &[(&str, &str)]) -> Vec<String> {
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
    let output: serde_json::Value = serde_json::from_str(&output).expect("json");
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(output["handBacks"], serde_json::json!([]));
    let findings = output["findings"].as_array().expect("findings");
    let text = |row: &serde_json::Value| {
        let message = row["message"].as_str().expect("message");
        let name = message.split('`').find(|part| part.chars().any(|letter| letter == '_') || *part == "PORT");
        format!("{}:{} {}", row["file"].as_str().expect("file"), row["line"], name.expect("name"))
    };
    findings.iter().map(text).collect()
}

fn client(case: &str, body: &str) -> Vec<String> {
    reported(case, &[NEXT, ("app/view.tsx", &format!("'use client';\n{body}"))])
}

#[test]
fn a_private_variable_in_a_client_module_is_reported() {
    let body = "export const View = () => <a href={`${process.env.API_URL}/x`}>{process.env['APP_NAME'] || 'x'}</a>;";
    assert_eq!(client("private", body), ["app/view.tsx:2 API_URL", "app/view.tsx:2 APP_NAME"]);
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
        "app/view.tsx:12 NEXT_PUBLIC_…",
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
        let barrel = ("lib/index.ts", "export * from './env';\nexport { key as renamed } from './env';");
        reported(case, &[NEXT, barrel, ("lib/env.ts", HELPER), ("app/view.tsx", &view(import, used))])
    };
    assert_eq!(run("member", "{ api }", "api.url()"), ["lib/env.ts:2 NEXT_PUBLIC_API"]);
    assert_eq!(run("renamed", "{ renamed }", "renamed"), ["lib/env.ts:3 NEXT_PUBLIC_KEY"]);
    assert_eq!(run("namespace", "* as lib", "lib.key"), ["lib/env.ts:3 NEXT_PUBLIC_KEY"]);
    assert_eq!(run("type", "type { api }", "null as unknown as typeof api"), Vec::<String>::new());
    assert_eq!(run("unused", "{ other }", "other"), Vec::<String>::new());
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
fn private_reads_in_shared_modules_need_no_stand_in() {
    let shared = "export const url = () => process.env.API_URL ?? 'http://localhost';
export const base = () => { if (process.env.HOST_URL) return process.env.HOST_URL; return ''; };
export const config = make({ secret: process.env.SECRET_KEY });
export const listed = { one: 1, secret: process.env.OTHER_KEY };
export const token = process.env.API_TOKEN || '';
export const level = () => process.env.LOG_LEVEL;";
    let view = "'use client';\nimport { url, base, config, listed, token, level } from '../shared';\nexport const v = [url(), base(), config, listed, token, level()];";
    let found = reported("shared", &[NEXT, ("shared.ts", shared), ("app/view.tsx", view)]);
    assert_eq!(found, ["shared.ts:2 HOST_URL", "shared.ts:2 HOST_URL", "shared.ts:5 API_TOKEN"]);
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
    assert_eq!(client("server", body), ["app/view.tsx:10 API_H", "app/view.tsx:11 API_I"]);
}

#[test]
fn server_modules_and_server_code_are_left_alone() {
    let action = "'use server';\nexport const save = async () => fetch(process.env.API_URL);";
    let only = "import 'server-only';\nexport const db = process.env.DATABASE_URL;";
    let page = "export default () => process.env.API_URL;";
    let view =
        "'use client';\nimport { save } from '../action';\nimport { db } from '../db';\nexport const v = [save, db];";
    let files = [NEXT, ("action.ts", action), ("db.ts", only), ("app/page.tsx", page), ("app/view.tsx", view)];
    assert!(reported("modules", &files).is_empty());
}

#[test]
fn names_the_next_config_puts_into_browser_code_are_left_alone() {
    let view = ("app/view.tsx", "'use client';\nexport const v = [process.env.API_URL, process.env.MODE_X];");
    let named =
        ("next.config.js", "module.exports = { distDir: process.env.MODE_X, env: { API_URL: process.env.API_URL } };");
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
    assert_eq!(reported("vite", &[manifest, config, ("src/a.ts", code)]), ["src/a.ts:1 API_URL"]);
    let prefixed = ("vite.config.ts", "export default { envPrefix: 'API_' };");
    assert!(reported("prefixed", &[manifest, prefixed, ("src/a.ts", code)]).is_empty());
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
