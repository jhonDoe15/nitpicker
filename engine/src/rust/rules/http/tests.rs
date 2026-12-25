use super::axum_paths::AxumPathSyntax;
use crate::rust::rules::per_item::tests::{messages, run};

fn lines(name: &str, version: &str, source: &str) -> Vec<usize> {
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", source)];
    let name = format!("axum-{name}");
    run(&AxumPathSyntax, &name, version, &sources)
        .into_iter()
        .map(|(_, line)| line)
        .collect()
}

const ROUTES: &str = "
use axum::{Router, routing::get};
fn app() -> Router {
    Router::new()
        .route(\"/users/:id\", get(show))
        .route(\"/users/{id}\", get(show))
        .route(\"/files/*rest\", get(show))
        .route(\"/files/{*rest}\", get(show))
        .route(r\"/raw/:id/x\", get(show))
        .nest(\"/api/:tenant\", Router::new().route(\"/:inner\", get(show)))
        .route_service(\"/{service}\", files())
}
";

#[test]
fn reports_the_old_syntax_since_0_8() {
    assert_eq!(lines("new", "axum = \"0.8.4\"\n", ROUTES), vec![5, 7, 9, 10, 10]);
}

#[test]
fn reports_the_new_syntax_before_0_8() {
    assert_eq!(lines("old", "axum = { version = \"0.7\" }\n", ROUTES), vec![6, 8, 11]);
}

#[test]
fn follows_a_router_held_in_a_name() {
    let source = "
use axum::Router;
fn kept() {
    let app = Router::new().route(\"/a\", x());
    let app = app.route(\"/:id\", x());
    app.fallback(x()).nest_service(\"/:rest\", y()).nest(\"/*rest\", y());
}
fn given(router: Router<AppState>) -> Router<AppState> { router.route(\"/:id\", x()) }
fn lent(router: &mut Router) { router.route(\"/:id.json\", x()); }
fn default() { axum::routing::Router::default().route(\"/:id\", x()); }
";
    assert_eq!(lines("held", "axum = \"0.8\"\n", source), vec![5, 6, 8, 9, 10]);
}

#[test]
fn accepts_text_that_is_no_parameter() {
    let literal = "
use axum::Router;
fn app(path: &str) {
    Router::new().route(\"/time/12:30\", x()).route(\"/{{id}}\", x()).route(\"/a*b\", x()).route(path, x());
    Router::new().route(\"/v1/{id}.json\", x()).route(\"/\", x());
}
";
    assert_eq!(lines("literal", "axum = \"0.8\"\n", literal), Vec::<usize>::new());
    let mixed = "use axum::Router;\nfn app() { Router::new().route(\"/{id}.json\", x()).route(\"/a{b}\", x()); }\n";
    assert_eq!(lines("mixed", "axum = \"0.7\"\n", mixed), Vec::<usize>::new());
}

#[test]
fn accepts_other_routers_and_unknown_versions() {
    let other = "
use actix_web::App;
use crate::own::Router;
fn app() {
    App::new().route(\"/:id\", x());
    Router::new().route(\"/:id\", x());
    make().route(\"/:id\", x());
}
";
    assert_eq!(
        lines("other", "axum = \"0.8\"\nactix-web = \"4\"\n", other),
        Vec::<usize>::new()
    );
    for (name, version) in [
        ("none", ""),
        ("any", "axum = \"*\"\n"),
        ("range", "axum = \">=0.7, <0.9\"\n"),
    ] {
        assert_eq!(lines(name, version, ROUTES), Vec::<usize>::new(), "{name}");
    }
    let off = "use axum::Router;\nfn app() { Router::new().without_v07_checks().route(\"/:id\", x()); }\n";
    assert_eq!(lines("off", "axum = \"0.8\"\n", off), Vec::<usize>::new());
}

#[test]
fn says_what_each_version_does() {
    let said = |name: &str, version: &str, path: &str| {
        let source = format!("use axum::Router;\nfn app() {{ Router::new().route(\"{path}\", x()); }}\n");
        let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", source.as_str())];
        messages(&AxumPathSyntax, &format!("axum-said-{name}"), version, &sources).remove(0)
    };
    let panics = "panics on this form when the router is built";
    assert!(said("colon", "axum = \"0.8\"\n", "/:id").ends_with(&format!("axum 0.8 {panics}. Write `{{id}}`.")));
    assert!(said("rest", "axum = \"0.7\"\n", "/{*rest}").ends_with(&format!("axum 0.7 {panics}. Write `*rest`.")));
    assert!(said("brace", "axum = \"0.7\"\n", "/{id}").contains("reads this as plain text"));
}

#[test]
fn accepts_a_crate_with_two_axum_versions() {
    let both = "axum = \"0.8\"\naxum07 = { package = \"axum\", version = \"0.7\" }\n";
    let source = "fn app() { axum07::Router::new().route(\"/:id\", x()); }\n";
    assert_eq!(lines("both", both, source), Vec::<usize>::new());
}
