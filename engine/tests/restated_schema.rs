use std::path::PathBuf;
use std::process::Command;

fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("np-stated-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    root
}

fn reported(name: &str, files: &[(&str, &str)]) -> Vec<(String, String, u64)> {
    let root = project(name, files);
    let list = root.join("list.txt");
    let out = root.join("out.json");
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    std::fs::write(&list, names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["stated-values", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    assert_eq!(report["handBacks"], serde_json::json!([]));
    let found = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let text = |key: &str| finding[key].as_str().expect("text").to_string();
            (text("rule"), text("file"), finding["line"].as_u64().expect("line"))
        })
        .collect();
    let _ = std::fs::remove_dir_all(&root);
    found
}

fn at(rule: &str, file: &str, line: u64) -> (String, String, u64) {
    (rule.to_string(), file.to_string(), line)
}

const SCHEMA: &str = "import { z } from 'zod';\n\
export const KINDS = ['a', 'b'] as const;\n\
export const ZColor = z.string().min(1);\n\
export type TColor = z.infer<typeof ZColor>;\n\
export const userSchema = z.object({\n\
  id: z.string().uuid(),\n\
  age: z.number().int().optional(),\n\
  kind: z.enum(KINDS).nullable(),\n\
  color: ZColor,\n\
  tags: z.array(z.string()),\n\
  meta: z.object({ at: z.coerce.date(), on: z.literal(true) }),\n\
});\n";

const WRITTEN: &str = "import type { KINDS, TColor } from './schema';\n\
export interface User {\n\
  id: string;\n\
  age?: number;\n\
  kind: (typeof KINDS)[number] | null;\n\
  color: TColor;\n\
  tags: string[];\n\
  meta: { at: Date; on: true };\n\
}\n";

#[test]
fn a_type_that_writes_out_every_field_of_a_schema_is_reported() {
    let found = reported("schema", &[("src/schema.ts", SCHEMA), ("src/user.ts", WRITTEN)]);
    assert_eq!(found, [at("restated-schema", "src/user.ts", 2)]);
}

#[test]
fn a_type_that_differs_from_the_schema_stays_silent() {
    let changes = [
        ("id: string;", "id: number;"),
        ("age?: number;", "age: number;"),
        ("kind: (typeof KINDS)[number] | null;", "kind: string | null;"),
        ("color: TColor;", "color: string;"),
        ("tags: string[];", "tags: readonly string[];"),
        ("tags: string[];", "tags: string[];\n  extra?: string;"),
        ("meta: { at: Date; on: true };", "meta: { at: string; on: true };"),
        ("interface User {", "interface Account {"),
        ("interface User {", "interface User extends Base {"),
    ];
    for (index, (from, to)) in changes.iter().enumerate() {
        let written = WRITTEN.replace(from, to);
        let name = format!("differs-{index}");
        let found = reported(&name, &[("src/schema.ts", SCHEMA), ("src/user.ts", &written)]);
        assert_eq!(found, [], "{to}");
    }
}

#[test]
fn a_schema_whose_type_cannot_be_read_or_is_already_checked_stays_silent() {
    let changes = [
        ("z.string().uuid()", "z.string().transform(Number)"),
        ("z.string().uuid()", "z.string().default('x')"),
        ("z.string().uuid()", "z.string().brand<'Id'>()"),
        ("z.string().uuid()", "z.unknown()"),
        ("z.string().uuid()", "z.string().refine((x): x is 'a' => x === 'a')"),
        ("userSchema = z", "userSchema: z.ZodType<User> = z"),
        ("});\n", "}).passthrough();\n"),
        ("from 'zod'", "from './z'"),
    ];
    for (index, (from, to)) in changes.iter().enumerate() {
        let schema = SCHEMA.replace(from, to);
        let name = format!("unread-{index}");
        let found = reported(&name, &[("src/schema.ts", &schema), ("src/user.ts", WRITTEN)]);
        assert_eq!(found, [], "{to}");
    }
}

#[test]
fn a_schema_in_another_package_stays_silent() {
    let files = [
        ("app/package.json", "{}"),
        ("app/schema.ts", SCHEMA),
        ("sdk/package.json", "{}"),
        ("sdk/user.ts", WRITTEN),
    ];
    assert_eq!(reported("layers", &files), []);
}

#[test]
fn an_alias_from_another_package_names_the_type_of_a_schema() {
    let files = [
        ("lib/package.json", "{}"),
        (
            "lib/color.ts",
            "import { z } from 'zod';\nexport const ZColor = z.string();\nexport type TColor = z.infer<typeof ZColor>;\n",
        ),
        ("app/package.json", "{}"),
        (
            "app/form.ts",
            "import { z } from 'zod';\nimport { ZColor, type TColor } from '../lib/color';\n\
             const ZForm = z.object({ light: ZColor, dark: ZColor.nullish() });\n\
             export type TForm = { light: TColor; dark?: TColor | null };\n",
        ),
    ];
    assert_eq!(reported("aliases", &files), [at("restated-schema", "app/form.ts", 4)]);
}

fn silent(name: &str, files: &[(&str, &str)]) {
    assert_eq!(reported(name, files), [], "{name}");
}

const PAIR: &str = "import { z } from 'zod';\n\
export const userSchema = z.object({ id: z.string(), nick: z.string().optional() });\n";

fn user(body: &str) -> String {
    format!("{PAIR}export interface User {{ {body} }}\n")
}

#[test]
fn an_optional_field_may_say_undefined_and_must_under_exact_optional_property_types() {
    let plain = user("id: string; nick?: string");
    let explicit = user("id: string; nick?: string | undefined");
    let strict = (
        "tsconfig.base.json",
        r#"{ "compilerOptions": { "exactOptionalPropertyTypes": true } }"#,
    );
    let extended = ("tsconfig.json", r#"{ "extends": "./tsconfig.base.json" }"#);
    assert_eq!(
        reported("loose", &[("src/a.ts", &plain)]),
        [at("restated-schema", "src/a.ts", 3)]
    );
    assert_eq!(
        reported("explicit", &[("src/a.ts", &explicit)]),
        [at("restated-schema", "src/a.ts", 3)]
    );
    silent("exact", &[strict, extended, ("src/a.ts", &plain)]);
    let found = reported("exact-explicit", &[strict, extended, ("src/a.ts", &explicit)]);
    assert_eq!(found, [at("restated-schema", "src/a.ts", 3)]);
}

#[test]
fn a_refinement_that_may_narrow_the_type_stays_silent() {
    let written = "export interface User { id: string; kind: string | null }\n";
    let schema = |check: &str| {
        format!(
            "import {{ z }} from 'zod';\nexport const userSchema = z.object({{ id: z.string(), kind: {check} }});\n{written}"
        )
    };
    silent(
        "inferred-predicate",
        &[("src/a.ts", &schema("z.string().nullable().refine((v) => v !== null)"))],
    );
    silent(
        "named-check",
        &[("src/a.ts", &schema("z.string().nullable().refine(isKind)"))],
    );
    let typed = schema("z.string().nullable().refine((v): boolean => v !== '')");
    assert_eq!(
        reported("boolean-check", &[("src/a.ts", &typed)]),
        [at("restated-schema", "src/a.ts", 3)]
    );
}

#[test]
fn a_schema_the_type_cannot_import_stays_silent() {
    let schema = PAIR.replace("export const", "const");
    let written = "export interface User { id: string; nick?: string }\n";
    silent("private", &[("src/schema.ts", &schema), ("src/user.ts", written)]);
    let listed = format!("{schema}export {{ userSchema }};\n");
    let found = reported("listed", &[("src/schema.ts", &listed), ("src/user.ts", written)]);
    assert_eq!(found, [at("restated-schema", "src/user.ts", 1)]);
}

#[test]
fn a_type_that_cannot_be_replaced_where_it_stands_stays_silent() {
    let schema = ("src/schema.ts", PAIR);
    let body = "interface User { id: string; nick?: string }\n";
    let exported = format!("export {body}");
    silent("ambient", &[schema, ("src/global.d.ts", &exported)]);
    silent("script", &[schema, ("src/global.ts", body)]);
    let merged = format!("export {body}export interface User {{ extra: string }}\n");
    silent("merged", &[schema, ("src/user.ts", &merged)]);
    let class = format!("export {body}export class User {{}}\n");
    silent("class", &[schema, ("src/user.ts", &class)]);
}

#[test]
fn a_field_that_refers_to_an_optional_or_unread_schema_stays_silent() {
    let written = "export interface User { id: string; nick: TNick }\n";
    for (index, nick) in ["z.string().optional()", "z.string().transform(Number)"]
        .iter()
        .enumerate()
    {
        let source = format!(
            "import {{ z }} from 'zod';\nexport const ZNick = {nick};\nexport type TNick = z.infer<typeof ZNick>;\n\
             export const userSchema = z.object({{ id: z.string(), nick: ZNick }});\n{written}"
        );
        silent(&format!("optional-ref-{index}"), &[("src/a.ts", &source)]);
    }
}

#[test]
fn a_name_means_what_the_module_that_writes_it_says() {
    let schema = "import { z } from 'zod';\ntype Status = 'on' | 'off';\n\
export const orderSchema = z.object({ id: z.string(), at: z.date(), status: z.union([z.literal('on'), \
z.literal('off')]) });\n";
    let written = |import: &str| format!("{import}export interface Order {{ id: string; at: Date; status: Status }}\n");
    let own = written("type Status = 'on' | 'off';\n");
    let found = reported("own", &[("src/schema.ts", schema), ("src/order.ts", &own)]);
    assert_eq!(found, [at("restated-schema", "src/order.ts", 2)]);
    let library = written("import type { Status } from 'statuses';\n");
    silent("library", &[("src/schema.ts", schema), ("src/order.ts", &library)]);
    let date = written("import type { Date } from './date';\ntype Status = 'on' | 'off';\n");
    silent("date", &[("src/schema.ts", schema), ("src/order.ts", &date)]);
}
