use super::{cache, dependency, major_minor, resolved};
use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{View, report};
use crate::rust::rules::{found, found_in};
use std::path::Path;
use std::rc::Rc;

const APP: &str = "tests/fixtures/rust/rules/crate-model/app/src/lib.rs";

/// Reports the canonical path of each call and macro call of a file, `-` for what the model does not place.
struct Resolved;

impl FileRule for Resolved {
    fn id(&self) -> &'static str {
        "probe-resolved"
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        let view = View::of(file);
        for id in view.all() {
            if matches!(view.kind(id), "call_expression" | "macro_invocation") {
                let message = resolved(&view, id).unwrap_or_else(|| "-".to_string());
                report(&view, id, self.id(), message, out);
            }
        }
    }
}

fn messages(rule: &dyn FileRule, path: &str) -> Vec<String> {
    found_in(rule, path).into_iter().map(|found| found.message).collect()
}

/// The messages the probe reports for a text, as the file at the path.
fn probe(path: &str, text: &str) -> Vec<String> {
    found(&Resolved, path, text)
        .into_iter()
        .map(|found| found.message)
        .collect()
}

fn parse(path: &str) -> SourceFile {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    crate::engine::runner::parse(&path, &crate::rust::Rust).expect("parse")
}

fn source(path: &str, text: &str) -> SourceFile {
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
    SourceFile {
        path: path.into(),
        text: text.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    }
}

/// What the model answers for each node of a kind with the given text, in document order.
fn answers(path: &str, text: &str, kind: &str, node_text: &str) -> Vec<Option<String>> {
    let file = source(path, text);
    let view = View::of(&file);
    view.all()
        .filter(|id| view.kind(*id) == kind && view.text(*id) == node_text)
        .map(|id| resolved(&view, id))
        .collect()
}

#[test]
fn calls_resolve_through_imports_aliases_and_macro_arguments_but_not_locals() {
    let expected = [
        "std::thread::sleep",
        "std::time::Duration::from_millis",
        "tokio::time::sleep",
        "std::time::Duration::from_millis",
        "tokio::select",
        "tokio::time::sleep",
        "tokio::select",
        "std::thread::sleep",
        "-",
        "-",
        "std::thread::sleep",
        "-",
        "-",
        "-",
        "-",
        "-",
    ];
    assert_eq!(messages(&Resolved, APP), expected);
}

#[test]
fn dependencies_give_their_locked_versions_and_major_minor_reads_the_version_forms() {
    let file = parse(APP);
    let view = View::of(&file);
    assert_eq!(dependency(&view, "axum").as_deref(), Some("0.8.4"));
    assert_eq!(dependency(&view, "tokio").as_deref(), Some("1.40.0"));
    assert_eq!(dependency(&view, "serde"), None);
    let forms = [
        "0.8.4",
        "0.8",
        "^0.7",
        "=0.7.5",
        "~1.2",
        "1.40.0",
        "1.0.0-alpha.3",
        " 0.8 ",
    ];
    let read: Vec<Option<(u64, u64)>> = forms.iter().map(|form| major_minor(form)).collect();
    assert_eq!(
        read,
        [
            Some((0, 8)),
            Some((0, 8)),
            Some((0, 7)),
            Some((0, 7)),
            Some((1, 2)),
            Some((1, 40)),
            Some((1, 0)),
            Some((0, 8))
        ]
    );
    for form in [
        ">=0.7",
        ">=0.7, <0.9",
        "0.7, <0.9",
        "1.2.3 - 1.5",
        "*",
        "0.7.*",
        "1",
        "^1",
        "",
        "0.x",
    ] {
        assert_eq!(major_minor(form), None, "{form}");
    }
}

#[test]
fn paths_and_types_resolve_to_the_path_they_name() {
    let text = "use std::time::Duration as Span;\nfn f(at: std::time::Instant, span: Span) -> Option<Span> { None }\n";
    let file = source("src/a.rs", text);
    let view = View::of(&file);
    let scoped = view
        .all()
        .find(|id| view.kind(*id) == "scoped_type_identifier")
        .expect("path type");
    assert_eq!(resolved(&view, scoped).as_deref(), Some("std::time::Instant"));
    assert_eq!(
        answers("src/a.rs", text, "type_identifier", "Span"),
        vec![Some("std::time::Duration".to_string()); 2]
    );
}

#[test]
fn one_cache_serves_each_parse_of_a_file_and_another_file_gets_its_own() {
    let app = parse(APP);
    let again = parse(APP);
    let other = source("src/a.rs", "fn f() {}\n");
    assert!(Rc::ptr_eq(&cache(&app), &cache(&again)));
    assert!(!Rc::ptr_eq(&cache(&app), &cache(&other)));
}

#[test]
fn the_same_text_under_another_path_gets_its_own_answer() {
    let text = "fn pause() {}\nfn f() { crate::pause(); }\n";
    let app = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(APP)
        .to_string_lossy()
        .into_owned();
    assert_eq!(probe(&app, text), ["crate_model_app::pause"]);
    assert_eq!(probe("src/a.rs", text), ["-"]);
    assert_eq!(probe(&app, text), ["crate_model_app::pause"]);
}

#[test]
fn answers_stay_right_when_files_of_the_same_length_alternate() {
    let first = "use std::thread::sleep as nap;\nfn f() { nap(1); }\n";
    let second = "use std::thread::spawn as nap;\nfn f() { nap(1); }\n";
    assert_eq!(probe("src/a.rs", first), ["std::thread::sleep"]);
    assert_eq!(probe("src/a.rs", second), ["std::thread::spawn"]);
    assert_eq!(probe("src/a.rs", first), ["std::thread::sleep"]);
}

#[test]
fn a_generic_parameter_shadows_an_import_of_its_name() {
    let text = "use std::fmt::Display as T;\nfn f<T: Default>() { T::default(); let x: T = T::default(); }\n";
    assert_eq!(probe("src/a.rs", text), ["-", "-"]);
    let types = answers("src/a.rs", text, "type_identifier", "T");
    assert!(!types.is_empty() && types.iter().all(Option::is_none), "{types:?}");
}

#[test]
fn a_select_branch_binding_shadows_an_import_in_its_handler_only() {
    let bound = "use std::thread::sleep;\nfn f() { tokio::select! { sleep = fut => { sleep(1) } } }\n";
    let other = "use std::thread::sleep;\nfn f() { tokio::select! { other = fut => { sleep(1) } } }\n";
    assert_eq!(answers("src/a.rs", bound, "call_expression", "sleep(1)"), [None]);
    assert_eq!(
        answers("src/a.rs", other, "call_expression", "sleep(1)"),
        [Some("std::thread::sleep".to_string())]
    );
}

#[test]
fn a_local_named_like_an_import_stays_unresolved_inside_a_macro_argument() {
    let text =
        "use std::thread::sleep;\nfn f(x: u8) {\nlet sleep = |p: u8| p;\ntokio::select! { _ = sleep(x) => {} }\n}\n";
    assert_eq!(answers("src/a.rs", text, "call_expression", "sleep(x)"), [None]);
}

#[test]
fn a_dependency_the_lock_does_not_hold_gives_its_requirement() {
    let file = parse(APP);
    let view = View::of(&file);
    assert_eq!(dependency(&view, "itoa").as_deref(), Some("1"));
}

#[test]
fn a_struct_literal_names_its_type_as_a_path() {
    let text = "use std::time::Duration;\nfn f() { let d = Duration { secs: 1, nanos: 0 }; }\n";
    let names = answers("src/a.rs", text, "type_identifier", "Duration");
    assert_eq!(
        names.last(),
        Some(&Some("std::time::Duration".to_string())),
        "{names:?}"
    );
}

#[test]
fn a_name_bound_by_a_select_branch_pattern_names_no_path() {
    let text = "use std::thread::sleep;\nfn f() { tokio::select! { Some(sleep) = x => { sleep() } } }\n";
    let names = answers("src/a.rs", text, "identifier", "sleep");
    assert!(!names.is_empty() && names.iter().all(Option::is_none), "{names:?}");
}

#[test]
fn a_name_a_definition_gives_is_no_path_but_a_function_used_as_a_value_is() {
    let text = "use std::thread::sleep as nap;\nimpl S { fn nap(&self) {} }\nfn f() { let f = nap; }\n";
    assert_eq!(
        answers("src/a.rs", text, "identifier", "nap"),
        [None, None, Some("std::thread::sleep".to_string())]
    );
}

#[test]
fn a_local_hides_an_import_only_where_it_is_visible() {
    let file = |body: &str| format!("use std::thread::sleep;\nfn f(v: Option<u8>) {{ {body} }}\n");
    let hidden = [
        "let sleep = g; sleep(1);",
        "for sleep in v { sleep(1); }",
        "if let Some(sleep) = v { sleep(1); }",
        "while let Some(sleep) = v { sleep(1); }",
        "match v { Some(sleep) => sleep(1), None => () }",
        "match v { Some(a) if let Some(sleep) = a => sleep(1), _ => () }",
        "run(|sleep: Go| sleep(1));",
        "let At { sleep, .. } = v; sleep(1);",
        "if let Some(sleep) = v && sleep(1) { }",
    ];
    for body in hidden {
        assert_eq!(
            answers("src/a.rs", &file(body), "call_expression", "sleep(1)"),
            [None],
            "{body}"
        );
    }
    let visible = [
        "{ let sleep = 1; } sleep(1);",
        "for sleep in v {} sleep(1);",
        "if let Some(sleep) = v {} else { sleep(1); }",
        "if let Some(sleep) = v {} sleep(1);",
        "match v { Some(sleep) => (), None => sleep(1) }",
        "run(|sleep| 1); sleep(1);",
        "sleep(1); let sleep = 1;",
        "let sleep = sleep(1);",
    ];
    for body in visible {
        let found = answers("src/a.rs", &file(body), "call_expression", "sleep(1)");
        assert_eq!(found, [Some("std::thread::sleep".to_string())], "{body}");
    }
}

#[test]
fn a_constructor_in_a_pattern_binds_no_name() {
    let text = "use a::{Some, None, Unit};\nfn f(v: T) { let Some(x) = v else { return }; if let None = v {} match v { m::Unit(y) if Unit(3) => (), _ => () } Some(1); None(2); Unit(4); }\n";
    for (call, path) in [
        ("Some(1)", "a::Some"),
        ("None(2)", "a::None"),
        ("Unit(3)", "a::Unit"),
        ("Unit(4)", "a::Unit"),
    ] {
        assert_eq!(
            answers("src/a.rs", text, "call_expression", call),
            [Some(path.to_string())],
            "{call}"
        );
    }
}

#[test]
fn an_item_declared_in_a_block_of_macro_arguments_hides_an_import() {
    let file = |block: &str| format!("use std::time::Duration;\nfn f() {{ println!(\"{{}}\", {block}); }}\n");
    let hidden = [
        "{ struct Duration; Duration::new() }",
        "{ enum Duration {} Duration::new() }",
        "{ type Duration = u8; Duration::new() }",
        "{ use other::*; Duration::new() }",
        "{ mod Duration {} if yes { Duration::new() } }",
    ];
    for block in hidden {
        assert_eq!(
            answers("src/a.rs", &file(block), "call_expression", "Duration::new()"),
            [None],
            "{block}"
        );
    }
    let visible = [
        "{ struct Span; Duration::new() }",
        "{ { struct Duration; } Duration::new() }",
        "{ fn Duration() {} Duration::new() }",
        "{ use std::time::Duration; Duration::new() }",
        "{ use std::time::*; use std::time::Duration; Duration::new() }",
        "{ use std::time::Duration as Span; Duration::new() }",
        "{ use other::Duration::{self as Span}; Duration::new() }",
    ];
    for block in visible {
        let found = answers("src/a.rs", &file(block), "call_expression", "Duration::new()");
        assert_eq!(found, [Some("std::time::Duration::new".to_string())], "{block}");
    }
    for (block, path) in [
        ("use other::Duration;", "other::Duration::new"),
        ("use other::Span as Duration;", "other::Span::new"),
    ] {
        let found = answers(
            "src/a.rs",
            &file(&format!("{{ {block} Duration::new() }}")),
            "call_expression",
            "Duration::new()",
        );
        assert_eq!(found, [Some(path.to_string())], "{block}");
    }
    for block in [
        "{ use other::*; ::std::mem::drop(1) }",
        "{ use std::time::Instant; std::mem::drop(1) }",
    ] {
        let call = if block.contains("::std") {
            "::std::mem::drop(1)"
        } else {
            "std::mem::drop(1)"
        };
        let found = answers("src/a.rs", &file(block), "call_expression", call);
        assert_eq!(found, [Some("std::mem::drop".to_string())], "{block}");
    }
}

#[test]
fn a_lone_name_in_a_block_of_macro_arguments_reads_the_blocks_items() {
    let file = |block: &str| format!("use std::thread::sleep;\nfn f() {{ println!(\"{{}}\", {block}); }}\n");
    let last = |block: &str| answers("src/a.rs", &file(block), "identifier", "sleep").pop().flatten();
    assert_eq!(last("{ fn sleep() {} run(sleep) }"), None);
    assert_eq!(
        last("{ use std::mem::drop as sleep; run(sleep) }"),
        Some("std::mem::drop".to_string())
    );
    assert_eq!(last("{ run(sleep) }"), Some("std::thread::sleep".to_string()));
}

#[test]
fn the_types_of_a_file_with_thousands_of_items_are_read_in_time() {
    const ITEMS: usize = 20_000;
    let structs: String = (0..ITEMS)
        .map(|at| format!("pub struct S{at} {{ pub a: u32 }}\n"))
        .collect::<Vec<_>>()
        .concat();
    let functions: String = (0..ITEMS)
        .map(|at| format!("pub fn f{at}(x: S{at}) -> u32 {{ let y: S{at} = x; y.a }}\n"))
        .collect::<Vec<_>>()
        .concat();
    let file = source("src/a.rs", &format!("{structs}{functions}"));
    let view = View::of(&file);
    let started = std::time::Instant::now();
    assert_eq!(view.bindings().all().len(), 2 * ITEMS);
    assert!(started.elapsed().as_secs() < 10, "took {:?}", started.elapsed());
}
