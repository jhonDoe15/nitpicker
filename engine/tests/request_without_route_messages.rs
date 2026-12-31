//! What a finding of `request-without-route` says, where it points and what it is known by.
mod request_without_route;

use request_without_route::findings;
use serde_json::Value;

const READ: &str = "export async function GET() { return Response.json([]); }";

/// The only finding of a case.
fn only(files: &str) -> Value {
    let mut found = findings(&format!("=== only\n{files}"), "only");
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn said(files: &str) -> String {
    only(files)["message"].as_str().expect("message").to_string()
}

#[test]
fn a_refused_method_names_the_route_file_and_what_it_accepts() {
    let route = "export const GET = read, PUT = read, DELETE = read;\nconst read = () => new Response();";
    let call = "export const save = (id: string) => fetch(`/api/templates/${id}`, { method: 'PATCH' });";
    assert_eq!(
        said(&format!(
            "--- app/api/templates/[id]/route.ts\n{route}\n--- lib/save.ts\n{call}\n"
        )),
        "No route accepts `PATCH /api/templates/*`, so this request always fails: `app/api/templates/[id]/route.ts` \
         accepts only `GET`, `PUT` and `DELETE`. Send one of these, or handle `PATCH` in that file."
    );
}

#[test]
fn a_page_handler_is_named_with_the_methods_it_lets_in() {
    let route =
        "export default (req, res) => {\n  if (req.method !== 'POST') return res.status(405).end();\n  res.end();\n};";
    assert_eq!(
        said(&format!(
            "--- pages/api/orders.ts\n{route}\n--- lib/orders.ts\nfetch('/api/orders');\n"
        )),
        "No route accepts `GET /api/orders`, so this request always fails: `pages/api/orders.ts` accepts only `POST`. \
         Send that, or handle `GET` in that file."
    );
}

#[test]
fn a_route_file_without_handlers_says_so() {
    let route = "export default () => new Response();";
    assert_eq!(
        said(&format!(
            "--- app/api/ping/route.ts\n{route}\n--- lib/ping.ts\nfetch('/api/ping');\n"
        )),
        "No route accepts `GET /api/ping`, so this request always fails: `app/api/ping/route.ts` exports no function \
         named after a method. Export `GET` from that file."
    );
}

#[test]
fn a_method_in_lower_case_is_told_how_to_be_written() {
    let route = "export const PATCH = () => new Response();";
    let call = "fetch('/api/tasks', { method: 'patch' });";
    assert_eq!(
        said(&format!(
            "--- app/api/tasks/route.ts\n{route}\n--- lib/tasks.ts\n{call}\n"
        )),
        "No route accepts `patch /api/tasks`, so this request always fails: `fetch` sends `patch` as it is written, \
         and method names are case-sensitive. Write `PATCH`."
    );
}

#[test]
fn a_missing_route_says_which_file_would_serve_it() {
    let missing = |route: &str, address: &str| said(&format!("--- {route}\n{READ}\n--- lib/a.ts\nfetch({address});\n"));
    assert_eq!(
        missing("src/app/api/users/route.ts", "'/api/teams?all=1'"),
        "No route serves `/api/teams`, so this request always fails. Correct the address, or add the route as \
         `src/app/api/teams/route.ts`."
    );
    assert_eq!(
        missing("app/api/kg/route.ts", "`/api/kg/${docId}/build`"),
        "No route serves `/api/kg/*/build`, so this request always fails. Correct the address, or add the route as \
         `app/api/kg/[id]/build/route.ts`."
    );
    assert_eq!(
        missing("app/api/kg/[docId]/route.ts", "`/api/kg/${id}/build`"),
        "No route serves `/api/kg/*/build`, so this request always fails. Correct the address, or add the route as \
         `app/api/kg/[docId]/build/route.ts`."
    );
    let pages = "--- pages/api/users.ts\nexport default (req, res) => res.end();\n--- lib/a.ts\nfetch('/api/teams');\n";
    assert!(
        said(pages).ends_with("add the route as `pages/api/teams.ts`."),
        "{}",
        said(pages)
    );
}

#[test]
fn a_finding_points_at_the_start_of_the_request() {
    let call = "export const add = () =>\n  save(fetch('/api/users', {\n    method: 'POST',\n  }));";
    let found = only(&format!(
        "--- app/api/users/route.ts\n{READ}\n--- lib/users.ts\n{call}\n"
    ));
    assert_eq!(
        (found["file"].as_str(), found["line"].as_u64()),
        (Some("lib/users.ts"), Some(2))
    );
    assert_eq!(found["column"].as_u64(), Some(8));
}

#[test]
fn a_request_through_a_helper_points_at_the_call_that_names_the_address() {
    let helper = "export const get = (address: string) => fetch(address);";
    let call = "import { get } from './http';\nexport const teams = () => get('/api/teams');";
    let files = format!("--- app/api/users/route.ts\n{READ}\n--- lib/http.ts\n{helper}\n--- lib/teams.ts\n{call}\n");
    let found = only(&files);
    assert_eq!(
        (found["file"].as_str(), found["line"].as_u64()),
        (Some("lib/teams.ts"), Some(2))
    );
    assert_eq!(found["column"].as_u64(), Some(28));
}

#[test]
fn a_finding_is_known_by_its_request_and_not_by_the_names_of_values() {
    let of = |call: &str| only(&format!("--- app/api/kg/route.ts\n{READ}\n--- lib/a.ts\n{call}\n"))["data"].clone();
    let (before, after) = (
        of("fetch(`/api/kg/${docId}/build`);"),
        of("\nfetch('/api/kg/' + doc.id + '/build/?a=1');"),
    );
    assert_eq!(before["subject"], "/api/kg/*/build");
    assert_eq!(after, before);
}

#[test]
fn two_wrong_branches_of_one_request_are_two_findings() {
    let call = "fetch('/api/users', { method: gone ? 'DELETE' : 'PUT' });";
    let found = findings(
        &format!("=== two\n--- app/api/users/route.ts\n{READ}\n--- lib/a.ts\n{call}\n"),
        "two",
    );
    let mut subjects: Vec<&str> = found
        .iter()
        .filter_map(|each| each["data"]["subject"].as_str())
        .collect();
    subjects.sort_unstable();
    assert_eq!(subjects, ["DELETE /api/users", "PUT /api/users"]);
}

#[test]
fn a_project_without_next_is_not_read() {
    let manifest = r#"{ "dependencies": { "react": "19.0.0" } }"#;
    let broken = "export const = ;";
    let found = findings(
        &format!("=== only\n--- package.json\n{manifest}\n--- lib/broken.ts\n{broken}\n"),
        "only",
    );
    assert_eq!(found, Vec::<Value>::new());
}
