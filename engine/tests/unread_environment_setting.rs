use std::path::PathBuf;
use std::process::Command;

const PACKAGE: (&str, &str) = ("package.json", r#"{ "name": "shop", "private": true, "dependencies": { "zod": "4" } }"#);
const SCHEMA: &str = "import { z } from 'zod';\n\
    const schema = z.object({\n\
      SHOP_CURRENCY: z.string(),\n\
      SHOP_RETRY_LIMIT: z.coerce.number().default(3),\n\
    });\n\
    export const env = schema.parse(process.env);\n";
const READER: (&str, &str) = ("src/prices.ts", "import { env } from './env';\nexport const money = env.SHOP_CURRENCY;\n");

struct Case<'a> {
    schema: &'a str,
    files: Vec<(&'a str, &'a str)>,
    project: &'a str,
}

fn case<'a>(schema: &'a str, files: &[(&'a str, &'a str)]) -> Case<'a> {
    let mut all = vec![PACKAGE, READER];
    all.retain(|(name, _)| !files.iter().any(|(other, _)| other == name));
    all.extend(files);
    Case { schema, files: all, project: "" }
}

impl Case<'_> {
    fn run(&self, name: &str) -> Vec<String> {
        let root: PathBuf = std::env::temp_dir().join(format!("np-settings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".git")).expect("repository");
        let schema = format!("{}src/env.ts", self.project);
        for (file, text) in self.files.iter().copied().chain([(schema.as_str(), self.schema)]) {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
            std::fs::write(path, text).expect("fixture");
        }
        std::fs::write(root.join(".git/list"), "src/env.ts").expect("list");
        let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args(["stated-values", "--rules", "unread-setting", "--project"])
            .arg(root.join(self.project))
            .arg("--files")
            .arg(root.join(".git/list"))
            .arg("--out")
            .arg(root.join(".git/out"))
            .status()
            .expect("engine");
        assert!(status.success());
        let text = std::fs::read_to_string(root.join(".git/out")).expect("report");
        let report: serde_json::Value = serde_json::from_str(&text).expect("json");
        let _ = std::fs::remove_dir_all(&root);
        let rows = report["findings"].as_array().expect("findings");
        rows.iter()
            .map(|it| format!("{}:{}", it["line"], it["data"]["subject"].as_str().expect("subject")))
            .collect()
    }
}

fn check(name: &str, schema: &str, files: &[(&str, &str)], expected: &[&str]) {
    assert_eq!(case(schema, files).run(name), expected, "{name}");
}

const UNREAD: &[&str] = &["4:SHOP_RETRY_LIMIT"];

#[test]
fn a_variable_nothing_reads_is_reported_at_its_key() {
    check("plain", SCHEMA, &[], UNREAD);
    let created = "import { createEnv } from '@t3-oss/env-core';\nimport { z } from 'zod';\n\
        const base = { server: { SHOP_LOST: z.string() }, values: { SHOP_LOST: process.env.SHOP_LOST } };\n\
        export const env = createEnv({\n\
          server: { ...base.server, SHOP_CURRENCY: z.string() },\n\
          client: { NEXT_PUBLIC_SHOP_NAME: z.string() },\n\
          runtimeEnv: { ...base.values, SHOP_CURRENCY: process.env.SHOP_CURRENCY,\n\
            NEXT_PUBLIC_SHOP_NAME: process.env.NEXT_PUBLIC_SHOP_NAME },\n\
        });\n";
    check("created", created, &[], &["3:SHOP_LOST", "6:NEXT_PUBLIC_SHOP_NAME"]);
    let wrapped = SCHEMA.replace(
        "export const env = schema.parse(process.env);",
        "const parsed = schema.strict().safeParse(process.env);\nif (!parsed.success) throw parsed.error;\n\
         const all = { ...parsed.data, SHOP_MODE: 'a' };\nexport { all as env };",
    );
    check("wrapped", &wrapped, &[], UNREAD);
}

#[test]
fn a_file_that_only_sets_or_describes_a_variable_does_not_read_it() {
    let files = [
        (".env.example", "SHOP_RETRY_LIMIT=3\n"),
        ("README.md", "Set `SHOP_RETRY_LIMIT`, read as `$SHOP_RETRY_LIMIT`.\n"),
        ("compose.yml", "environment:\n  SHOP_RETRY_LIMIT: ${SHOP_RETRY_LIMIT:-3}\n"),
        ("turbo.json", "{ \"globalEnv\": [\"SHOP_RETRY_LIMIT\"] }\n"),
        ("Dockerfile", "ARG SHOP_RETRY_LIMIT\nENV SHOP_RETRY_LIMIT=$SHOP_RETRY_LIMIT\n"),
        (".github/workflows/a.yml", "env:\n  VARS_LIMIT: ${{ vars.SHOP_RETRY_LIMIT }}\n"),
        ("src/env.d.ts", "declare namespace NodeJS { interface ProcessEnv { SHOP_RETRY_LIMIT: string } }\n"),
        ("dist/env.js", "z.object({ SHOP_RETRY_LIMIT: z.string() })\n"),
    ];
    check("set", SCHEMA, &files, UNREAD);
}

#[test]
fn a_variable_read_anywhere_in_the_repository_is_not_reported() {
    let readers = [
        ("src/limit.ts", "import { env } from './env';\nexport const { SHOP_RETRY_LIMIT: limit } = env;\n"),
        ("worker/index.js", "console.log(process.env['SHOP_RETRY_LIMIT']);\n"),
        ("src/limit.test.ts", "test('a', () => env.SHOP_RETRY_LIMIT);\n"),
        ("src/limit.ts", "export const read = (part) => process.env[`SHOP_${part}`];\n"),
        ("src/limit.ts", "export const read = (part) => process.env[part + '_RETRY_LIMIT'];\n"),
        ("src/Page.vue", "<template>{{ env.SHOP_RETRY_LIMIT }}</template>\n"),
        ("run.sh", "serve --retries \"$SHOP_RETRY_LIMIT\"\n"),
        ("compose.yml", "command: serve --retries ${SHOP_RETRY_LIMIT}\n"),
        ("compose.yml", "environment:\n  RETRIES: ${SHOP_RETRY_LIMIT}\n"),
        ("prisma/schema.prisma", "datasource db { url = env(\"SHOP_RETRY_LIMIT\") }\n"),
        ("patches/a.patch", "+  if (process.env.SHOP_RETRY_LIMIT) {\n"),
        ("scripts/a.py", "os.environ['SHOP_RETRY_LIMIT']\n"),
    ];
    for (at, reader) in readers.into_iter().enumerate() {
        check(&format!("read{at}"), SCHEMA, &[reader], &[]);
    }
}

#[test]
fn a_setting_the_schema_file_reads_or_retires_is_not_reported() {
    let changed = [
        SCHEMA.replace("});\n", "}).superRefine((env, context) => env.SHOP_RETRY_LIMIT > 9 && context.addIssue());\n"),
        format!("{SCHEMA}if (env.SHOP_RETRY_LIMIT > 9) throw new Error();\n"),
        SCHEMA.replace("SHOP_RETRY_LIMIT:", "/** @deprecated */\nSHOP_RETRY_LIMIT:"),
        SCHEMA.replace("z.coerce.number().default(3)", "z.undefined()"),
        SCHEMA.replace("});\n", "}).transform((all) => rename(all));\n"),
        SCHEMA.replace("schema.parse(process.env)", "schema.parse(request.body)"),
    ];
    for (at, schema) in changed.iter().enumerate() {
        check(&format!("own{at}"), schema, &[], &[]);
    }
}

#[test]
fn an_object_whose_values_are_listed_or_sent_on_is_not_reported() {
    let users = [
        "export const all = Object.entries(env);",
        "export const all = JSON.stringify(env);",
        "export const start = () => spawn('serve', [], { env });",
        "export const start = () => spawn('serve', [], { env: { ...env } });",
        "const { SHOP_CURRENCY, ...others } = env; export const all = others;",
        "export class All { all = env; }",
        "export const all = [env];",
        "const show = (all: object) => Object.keys(all); export const all = show(env);",
        "import { show } from './show'; export const all = show({ settings: env });",
        "import { missing } from 'elsewhere'; export const all = missing(env);",
    ];
    let show = ("src/show.ts", "export function show({ settings }: Shown) { return { ...settings }; }\n");
    for (at, user) in users.into_iter().enumerate() {
        let text = format!("import {{ env }} from '@/env';\n{user}\n");
        check(&format!("whole{at}"), SCHEMA, &[show, ("src/user.ts", &text)], &[]);
    }
    let again = [("src/index.ts", "export { env as settings } from './env';\n"), ("src/user.ts", "import { settings } from '.';\nsend.all(settings);\n")];
    check("again", SCHEMA, &again, &[]);
    let lazy = [("src/user.ts", "export const all = async () => Object.keys((await import('./env')).env);\n")];
    check("lazy", SCHEMA, &lazy, &[]);
    let whole = [("src/user.ts", "import * as settings from './env';\nsend(settings.env);\n")];
    check("namespace", SCHEMA, &whole, &[]);
}

#[test]
fn an_object_followed_to_named_reads_hides_nothing() {
    let user = "import { env } from './env';\nimport { url } from './url';\n\
        const currency = (from = env) => from.SHOP_CURRENCY;\n\
        export const read = (name: 'SHOP_CURRENCY') => env[name];\n\
        export const all = [url(env), url({ ...env }), currency(), typeof env];\n\
        export const lazy = async () => { const { env } = await import('./env'); return env.SHOP_CURRENCY; };\n\
        const list = [{ env: 1 }].map((env) => ({ ...env }));\n";
    let url = "export function url(settings: Settings) { const own = settings; return own.SHOP_CURRENCY; }\n";
    let test = "import { env } from './env';\nvi.mock('./env', () => ({ env: { ...env } }));\n";
    let files = [("src/user.ts", user), ("src/url.ts", url), ("src/user.test.ts", test)];
    check("followed", SCHEMA, &files, UNREAD);
    let lazy = SCHEMA.replace(
        "export const env = schema.parse(process.env);",
        "let known: z.infer<typeof schema> | undefined;\n\
         export function settings() { if (!known) { known = schema.parse(process.env); } return known; }",
    );
    let reader = ("src/prices.ts", "import { settings } from './env';\nexport const money = () => settings().SHOP_CURRENCY;\n");
    check("function", &lazy, &[reader], UNREAD);
    let listed = ("src/prices.ts", "import { settings } from './env';\nexport const money = () => Object.keys(settings());\n");
    check("function-listed", &lazy, &[listed], &[]);
}

#[test]
fn a_variable_a_library_or_the_platform_may_read_is_not_reported() {
    let schema = SCHEMA.replace("SHOP_RETRY_LIMIT", "SENTRY_AUTH_TOKEN");
    check("unknown-tool", &schema, &[], &["4:SENTRY_AUTH_TOKEN"]);
    let package = ("package.json", r#"{ "private": true, "dependencies": { "@sentry/nextjs": "9" } }"#);
    check("tool", &schema, &[package], &[]);
    check("platform", &SCHEMA.replace("SHOP_RETRY_LIMIT", "NODE_EXTRA_CA_CERTS"), &[], &[]);
}

#[test]
fn a_repository_that_is_not_whole_or_publishes_the_schema_is_left_alone() {
    let package = ("package.json", r#"{ "name": "shop", "exports": "./src/env.ts" }"#);
    check("published", SCHEMA, &[package], &[]);
    let modules = (".gitmodules", "[submodule \"a\"]\n\tpath = extra\n\turl = https://example.com/a.git\n");
    check("missing-module", SCHEMA, &[modules], &[]);
    check("present-module", SCHEMA, &[modules, ("extra/a.txt", "a")], UNREAD);
}

#[test]
fn another_package_of_the_repository_counts_as_a_reader() {
    let package = |name: &'static str| format!(r#"{{ "name": "{name}", "private": true }}"#);
    let (settings, web) = (package("@shop/env"), package("@shop/web"));
    let reader = ("web/src/a.ts", "import { env } from '@shop/env';\nexport const a = env.SHOP_CURRENCY;\n");
    let other = ("web/src/b.ts", "import { env } from './env';\nexport const all = Object.keys(env);\n");
    let files = vec![("env/package.json", settings.as_str()), ("web/package.json", web.as_str()), reader, other];
    let mut one = Case { schema: SCHEMA, files, project: "env/" };
    assert_eq!(one.run("workspace"), UNREAD);
    one.files.push(("web/src/c.ts", "import { env } from '@shop/env';\nexport const all = Object.keys(env);\n"));
    assert_eq!(one.run("workspace-listed"), Vec::<String>::new());
}
