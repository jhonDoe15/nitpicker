use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

const GUARD: (&str, &str) = (
    "lib/session.ts",
    "import { cookies } from 'next/headers';
export async function requireUser() {
  const id = (await cookies()).get('session')?.value;
  if (!id) throw new Error('Sign in');
  return { id };
}
",
);
const DB: (&str, &str) = (
    "lib/db.ts",
    "import { PrismaClient } from '@prisma/client';\nexport const db = new PrismaClient();\n",
);
const CHECKED: (&str, &str) = (
    "actions/posts.ts",
    "'use server';
import { db } from '../lib/db';
import { requireUser } from '../lib/session';
export async function createPost(title: string) {
  const user = await requireUser();
  await db.post.create({ data: { title, userId: user.id } });
}
export async function renamePost(id: string, title: string) {
  await requireUser();
  await db.post.update({ where: { id }, data: { title } });
}
export async function deletePost(id: string) {
  await requireUser();
  await db.post.delete({ where: { id } });
}
",
);

/// `file:line name` of each finding.
fn reported(case: &str, files: &[(&str, &str)]) -> Vec<String> {
    let root: PathBuf = std::env::temp_dir().join(format!("np-server-action-{}-{case}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    std::fs::write(root.join("files.txt"), names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["server-action-without-auth", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let output: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("out.json")).expect("output")).expect("json");
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(output["handBacks"], serde_json::json!([]));
    let findings = output["findings"].as_array().expect("findings");
    let text = |row: &Value| {
        let name = row["data"]["subject"].as_str().expect("subject");
        format!("{}:{} {name}", row["file"].as_str().expect("file"), row["line"])
    };
    findings.iter().map(text).collect()
}

/// An app whose other actions check, with one more action `act` in `actions/more.ts`, used by a component.
fn act(case: &str, body: &str) -> Vec<String> {
    named(case, "act", body)
}

fn named(case: &str, name: &str, body: &str) -> Vec<String> {
    let action = format!("'use server';\nimport {{ db }} from '../lib/db';\n{body}");
    let view =
        format!("import {{ {name} }} from '../actions/more';\nexport const View = () => <form action={{{name}}} />;\n");
    let more = [
        ("package.json", "{}"),
        ("actions/more.ts", action.as_str()),
        ("app/view.tsx", view.as_str()),
    ];
    reported(case, &[&[GUARD, DB, CHECKED][..], &more[..]].concat())
}

const OPEN: [&str; 1] = ["actions/more.ts:3 act"];
const NONE: [&str; 0] = [];

#[test]
fn a_change_by_id_without_a_check_is_reported() {
    let of = |case, body| {
        act(
            case,
            &format!("export async function act(id: string, body: any) {{ {body} }}"),
        )
    };
    assert_eq!(of("delete", "await db.post.delete({ where: { id } });"), OPEN);
    assert_eq!(
        of(
            "update",
            "await db.post.update({ where: { id }, data: { title: body.title } });"
        ),
        OPEN
    );
    assert_eq!(
        of(
            "nested",
            "await db.post.updateMany({ where: { AND: [{ id: { in: body.ids } }] }, data: body });"
        ),
        OPEN
    );
    assert_eq!(
        of(
            "drizzle",
            "await db.update(posts).set({ title: body.title }).where(eq(posts.id, id));"
        ),
        OPEN
    );
    assert_eq!(of("mongoose", "await Post.findByIdAndDelete(id);"), OPEN);
    assert_eq!(of("sql", "await sql`DELETE FROM post WHERE id = ${id}`;"), OPEN);
    assert_eq!(
        of(
            "query",
            "await db.query('UPDATE post SET title = $1 WHERE id = $2', [body.title, id]);"
        ),
        OPEN
    );
}

#[test]
fn the_id_is_followed_through_variables() {
    let form = "export async function act(form: FormData) { const id = form.get('id') as string; \
                await db.post.delete({ where: { id } }); }";
    assert_eq!(act("form", form), OPEN);
    let own = "export async function act() { const post = await db.post.findFirst(); \
               await db.post.delete({ where: { id: post.id } }); }";
    assert_eq!(act("own-record", own), NONE);
    let new = "export async function act(title: string) { const post = await db.post.create({ data: { title } }); \
               await db.post.update({ where: { id: post.id }, data: { title } }); }";
    assert_eq!(act("new-record", new), NONE);
}

#[test]
fn a_check_anywhere_on_the_way_counts() {
    let direct = "import { requireUser } from '../lib/session';\nexport async function act(id: string) \
                  { await requireUser(); await db.post.delete({ where: { id } }); }";
    assert_eq!(act("direct", direct), NONE);
    let helper = "import { requireUser } from '../lib/session';\nconst mine = async (id: string) => \
                  { const user = await requireUser(); \
                  return db.post.findFirst({ where: { id, userId: user.id } }); };\n\
                  export async function act(id: string) \
                  { if (await mine(id)) await db.post.delete({ where: { id } }); }";
    assert_eq!(act("helper", helper), NONE);
    let wrapped = "import { withAuth } from '../lib/session';\n\
                   export const act = withAuth(async (id: string) => { await db.post.delete({ where: { id } }); });";
    assert_eq!(act("wrapped", wrapped), NONE);
    let cookie = "import { cookies } from 'next/headers';\nexport async function act(id: string) \
                  { const seen = (await cookies()).get('x'); if (seen) await db.post.delete({ where: { id } }); }";
    assert_eq!(act("cookie", cookie), NONE);
    let unknown = "import { check } from '@/missing';\nexport async function act(id: string) \
                   { await check(); await db.post.delete({ where: { id } }); }";
    assert_eq!(act("unresolved", unknown), NONE);
}

#[test]
fn actions_that_are_open_on_purpose_are_silent() {
    let of = |case, name: &str, body: &str| {
        named(
            case,
            name,
            &format!("export async function {name}(id: string, given: any) {{ {body} }}"),
        )
    };
    let views = "await db.post.update({ where: { id }, data: { views: { increment: 1 }, lastViewed: new Date() } });";
    assert_eq!(of("counter", "seen", views), NONE);
    let preview = "await db.post.update({ where: { id }, data: { preview: given, reviews: given } });";
    assert_eq!(of("no-counter", "seen", preview), ["actions/more.ts:3 seen"]);
    let secret = "await db.user.update({ where: { id, token: given }, data: { verified: true } });";
    assert_eq!(of("secret", "finish", secret), NONE);
    let sign_up = "await db.user.update({ where: { id }, data: { name: 'x' } });";
    assert_eq!(of("sign-up", "signUp", sign_up), NONE);
    assert_eq!(
        of("record", "deleteRecord", sign_up),
        ["actions/more.ts:3 deleteRecord"]
    );
    let create = "await db.post.create({ data: { id } });";
    assert_eq!(of("create", "add", create), NONE);
}

#[test]
fn a_supabase_client_acts_as_the_user_unless_it_holds_the_service_key() {
    let client = |key: &str| {
        format!(
            "import {{ createClient }} from '@supabase/supabase-js';\n\
             export const connect = () => createClient(process.env.URL!, process.env.{key}!);\n"
        )
    };
    let action = "'use server';\nimport { connect } from '../lib/connect';\nexport async function act(id: string) \
                  { const db = connect(); await db.from('posts').delete().eq('id', id); }\n";
    let view = "import { act } from '../actions/more';\nexport const View = () => <form action={act} />;\n";
    let of = |case, key| {
        let client = client(key);
        let more = [
            ("lib/connect.ts", client.as_str()),
            ("actions/more.ts", action),
            ("app/view.tsx", view),
        ];
        reported(case, &[&[GUARD, DB, CHECKED][..], &more[..]].concat())
    };
    assert_eq!(of("service", "SUPABASE_SERVICE_ROLE_KEY"), OPEN);
    assert_eq!(of("anon", "SUPABASE_ANON_KEY"), NONE);
}

const DELETES: &str = "'use server';
import { db } from '../lib/db';
export async function act(id: string) { await db.post.delete({ where: { id } }); }
";

#[test]
fn only_actions_that_the_browser_can_reach_are_reported() {
    let of = |case, more: &[(&str, &str)]| {
        reported(
            case,
            &[&[GUARD, DB, CHECKED, ("actions/more.ts", DELETES)][..], more].concat(),
        )
    };
    assert_eq!(of("unused", &[]), NONE);
    let route = "import { act } from '../../actions/more';\nexport const POST = () => act('1');\n";
    assert_eq!(of("route", &[("app/api/route.ts", route)]), NONE);
    let hook =
        "import { useState } from 'react';\nimport { act } from '../actions';\nexport const useAct = () => act;\n";
    let barrel = ("actions/index.ts", "export * from './more';\n");
    assert_eq!(of("barrel", &[barrel, ("hooks/act.ts", hook)]), OPEN);
}

#[test]
fn an_app_that_mostly_does_not_check_is_silent() {
    let view = (
        "app/view.tsx",
        "import { act } from '../actions/more';\nexport const View = () => <form action={act} />;\n",
    );
    let unchecked = CHECKED.1.replace("  await requireUser();\n", "");
    let files = [
        GUARD,
        DB,
        ("actions/posts.ts", unchecked.as_str()),
        ("actions/more.ts", DELETES),
        view,
    ];
    assert_eq!(reported("elsewhere", &files), NONE);
    let one = |at| {
        DELETES
            .lines()
            .last()
            .expect("action")
            .replace("act", &format!("open{at}"))
            + "\n"
    };
    let more = DELETES.to_string() + &(0..4).map(one).collect::<String>();
    assert_eq!(
        reported(
            "minority",
            &[GUARD, DB, CHECKED, ("actions/more.ts", more.as_str()), view]
        ),
        NONE
    );
}

#[test]
fn a_default_export_is_named_after_its_function() {
    let action = DELETES.replace("async function act", "default async function act");
    let view = "import remove from '../actions/more';\nexport const View = () => <form action={remove} />;\n";
    let files = [
        GUARD,
        DB,
        CHECKED,
        ("actions/more.ts", action.as_str()),
        ("app/view.tsx", view),
    ];
    assert_eq!(reported("default", &files), OPEN);
}

#[test]
fn a_renaming_barrel_and_a_hook_without_react_count_as_use() {
    let barrel = ("actions/index.ts", "export { act as drop } from './more';\n");
    let hook = "import { useMutation } from '@tanstack/react-query';\nimport { drop } from '../actions';\n\
                export const useDrop = () => useMutation({ mutationFn: drop });\n";
    let files = [
        GUARD,
        DB,
        CHECKED,
        ("actions/more.ts", DELETES),
        barrel,
        ("hooks/drop.ts", hook),
    ];
    assert_eq!(reported("renamed", &files), OPEN);
}

#[test]
fn a_service_client_made_in_the_action_module_counts() {
    let action = "import { createClient } from '@supabase/supabase-js';\n\
                  const store = createClient(process.env.URL!, process.env.SUPABASE_SERVICE_ROLE_KEY!);\n\
                  export async function act(id: string) { await store.from('posts').delete().eq('id', id); }";
    assert_eq!(act("own-client", action), ["actions/more.ts:5 act"]);
}
