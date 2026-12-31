use std::fmt::Write as _;

mod project_check;

use project_check::{assert_cases, reported};

const EVENT: &str = "export interface Event { id: string; at: Date; tags?: Set<string> }\n";

fn found(case: &str, body: &str) -> Vec<String> {
    let text = format!("import type {{ Event }} from './event';\n{body}");
    reported("lossy-json-type", case, &[("event.ts", EVENT), ("load.ts", &text)])
}

#[test]
fn a_date_in_the_type_of_a_response_is_reported() {
    let bodies = [
        (
            "cast",
            "export const load = async () => (await (await fetch('/e')).json()) as Event;",
        ),
        (
            "variable",
            "export const load = async (r: Response) => { const e: Event = await r.json(); return e; };",
        ),
        (
            "returned",
            "export async function load(r: Response): Promise<Event> { return r.json(); }",
        ),
        (
            "arrow",
            "export const load = async (r: Response): Promise<Event[]> => r.json();",
        ),
        (
            "named",
            "export const load = async (r: Response) => { const d = await r.json(); return d as Event; };",
        ),
        (
            "parsed",
            "export const load = (text: string) => JSON.parse(text) as Event;",
        ),
        (
            "copied",
            "export const copy = (event: Event) => JSON.parse(JSON.stringify(event)) as Event;",
        ),
        (
            "stored",
            "export const load = (): Event | null => JSON.parse(localStorage.getItem('e') ?? 'null');",
        ),
    ];
    for (case, body) in bodies {
        let [row] = found(case, body)
            .try_into()
            .unwrap_or_else(|rows| panic!("{case}: {rows:?}"));
        assert_eq!(
            row.replace("[]", "").replace(" | null", ""),
            "load.ts:2 Event Date at Set tags",
            "{case}"
        );
    }
}

#[test]
fn a_type_is_followed_through_names_and_members() {
    let body = "type Page = { items: Event[] } & { next: Partial<Row> }; interface Row extends Base { n: number }
interface Base { made: Date }
export const load = async (r: Response) => (await r.json()) as Page;";
    assert_eq!(
        found("followed", body),
        ["load.ts:4 Page Date items.at next.made Set items.tags"]
    );
}

#[test]
fn what_json_can_hold_is_fine() {
    let bodies = [
        (
            "text",
            "export const load = (t: string) => JSON.parse(t) as { at: string; n: number };",
        ),
        (
            "either",
            "export const load = (t: string) => JSON.parse(t) as { at: string | Date };",
        ),
        ("unknown", "export const load = (t: string): unknown => JSON.parse(t);"),
        (
            "own",
            "interface Date { year: number }\nexport const load = (t: string) => JSON.parse(t) as { at: Date };",
        ),
        ("other", "export const load = (e: unknown) => e as Event;"),
        (
            "argument",
            "export const load = (r: { json(a: string): Event }) => r.json('x') as Event;",
        ),
    ];
    for (case, body) in bodies {
        assert!(found(case, body).is_empty(), "{case}");
    }
}

#[test]
fn a_value_that_is_converted_is_fine() {
    let load = "export const load = (text: string) => { const raw = JSON.parse(text) as Event;";
    let bodies = [
        (
            "built",
            format!("{load} return {{ ...raw, at: new Date(raw.at), tags: new Set(raw.tags) }}; }};"),
        ),
        (
            "assigned",
            format!("{load} raw.at = new Date(raw.at); raw.tags = new Set(raw.tags); return raw; }};"),
        ),
        ("helper", format!("{load} return reviveEvent(raw); }};")),
        (
            "reviver",
            "export const load = (text: string) => JSON.parse(text, revive) as Event;".to_string(),
        ),
        (
            "library",
            "import superjson from 'superjson';\nexport const load = (t: string) => superjson.parse(t) as Event;"
                .into(),
        ),
    ];
    for (case, body) in bodies {
        assert!(found(case, &body).is_empty(), "{case}");
    }
    let half = format!("{load} return {{ ...raw, at: new Date(raw.at) }}; }};");
    assert_eq!(found("half", &half), ["load.ts:2 Event Set tags"]);
}

#[test]
fn types_that_json_cannot_hold_are_reported() {
    assert_cases(
        "lossy-json-type",
        "f.ts",
        "",
        include_str!("project_check/cases/lossy-reported.txt"),
    );
}

#[test]
fn types_and_values_that_hold_are_fine() {
    assert_cases(
        "lossy-json-type",
        "f.ts",
        "",
        include_str!("project_check/cases/lossy-fine.txt"),
    );
}

#[test]
fn a_type_with_many_ways_to_the_same_name_ends() {
    let mut body = "interface A0 { at: Date }\n".to_string();
    for at in 1..8 {
        let _ = writeln!(body, "interface A{at} {{ l: A{0}; r: A{0} }}", at - 1);
    }
    body += "export const load = (t: string) => JSON.parse(t) as A7;";
    assert_eq!(found("wide", &body).len(), 1);
}

#[test]
fn a_name_that_is_set_from_itself_ends() {
    let mut body = "export const load = (t: string) => { let a0 = JSON.parse(t);\n".to_string();
    for at in 1..3000 {
        let _ = writeln!(body, "const a{at} = a{};", at - 1);
    }
    body += "const again = again;\nconst last: Event = again; return a2999 as Event; };";
    assert!(found("chain", &body).is_empty());
}
