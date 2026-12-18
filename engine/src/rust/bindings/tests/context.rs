use super::{binding, file, node};
use crate::rust::bindings::{BodyKind, LoopContext};
use crate::rust::rules::support::View;

const BODIES: &str = r#"
async fn outer(m: Arc<Mutex<u8>>, items: Vec<u8>) {
    let returned = async move {
        nested().await;
    };
    tokio::task::spawn_blocking(move || {
        let taken = m.lock().unwrap();
        blocking_io();
    });
    items.iter().for_each(|item| inline(item));
    std::thread::spawn(|| on_thread());
    items.par_iter().for_each(|item| on_pool(item));
    rayon::join(|| left(), || right());
    std::thread::Builder::new().spawn(|| built());
    tokio::task::block_in_place(|| in_place());
    let lazy = async |x: u8| { later(x).await };
    fn helper() { in_helper(); }
    own().await;
}
fn returns() -> impl Future<Output = ()> {
    async move { inside().await }
}
"#;

#[test]
fn each_node_runs_in_its_innermost_async_or_sync_body() {
    let source = file(BODIES);
    let view = View::of(&source);
    let facts = view.bindings();
    let call = |text: &str| node(&view, "call_expression", text);
    let kind = |text: &str| facts.body(call(text)).map(|body| body.kind);
    let runs = |text: &str| facts.runs_in(call(text)).map(|body| body.kind);
    assert_eq!(kind("own()"), Some(BodyKind::AsyncFn));
    assert_eq!(kind("nested()"), Some(BodyKind::AsyncBlock));
    assert_eq!(kind("later(x)"), Some(BodyKind::AsyncClosure));
    assert_eq!(kind("in_helper()"), Some(BodyKind::Fn));
    assert_eq!(kind("inline(item)"), Some(BodyKind::Closure));
    assert_eq!(runs("inline(item)"), Some(BodyKind::AsyncFn), "a plain closure runs where it is");
    let handed_off = ["blocking_io()", "on_thread()", "on_pool(item)", "left()", "right()"];
    for handed in handed_off.into_iter().chain(["built()"]) {
        assert_eq!(runs(handed), Some(BodyKind::Blocking), "{handed}");
    }
    assert_eq!(runs("in_place()"), Some(BodyKind::Blocking));
    let taken = facts.runs_in(binding(&facts, "taken", 0).node).expect("body");
    assert!(!taken.kind.is_async(), "a guard taken inside spawn_blocking is in a sync body");
    assert!(facts.body(0).is_none() && facts.runs_in(0).is_none());
}

#[test]
fn awaits_belong_to_the_innermost_async_body_only() {
    let source = file(BODIES);
    let view = View::of(&source);
    let facts = view.bindings();
    let awaited = |text: &str| node(&view, "await_expression", text);
    let function = |text: &str| node(&view, "function_item", text);
    let block = |text: &str| node(&view, "async_block", text);
    assert_eq!(facts.awaits(function("async fn outer")), [awaited("own()")]);
    assert_eq!(facts.awaits(block("async move {\n        nested")), [awaited("nested()")]);
    assert!(facts.awaits(function("fn returns")).is_empty(), "the returned block's await");
    assert_eq!(facts.awaits(block("async move { inside")), [awaited("inside()")]);
    assert!(BodyKind::AsyncBlock.is_async() && BodyKind::AsyncClosure.is_async());
    assert!(!BodyKind::Fn.is_async() && !BodyKind::Closure.is_async());
}

const LOOPS: &str = r#"
fn loops(items: Vec<u8>) -> Result<(), E> {
    for item in items.iter() {
        if item.done() {
            stop_one();
            break;
        }
        keep_one();
    }
    'outer: loop {
        while waiting() {
            if fatal() { nested_exit(); break 'outer; }
            if retry() { nested_stay(); break; }
            spin();
        }
        'block: {
            if skip() { in_block(); break 'block; }
        }
        match next() {
            Some(x) => use_it(x),
            None => { on_none(); return Ok(()) }
        }
        if a() { if b() { deep(); } bail()?; }
        items.iter().for_each(|i| { if c() { return; } in_closure(i); });
    }
    after();
    Ok(())
}
"#;

#[test]
fn loop_context_names_the_innermost_loop_and_whether_the_branch_leaves_it() {
    let source = file(LOOPS);
    let view = View::of(&source);
    let facts = view.bindings();
    let around = |text: &str| facts.in_loop(node(&view, "call_expression", text));
    let looped = |kind: &str, text: &str| node(&view, kind, text);
    let (for_loop, outer) = (looped("for_expression", "for"), looped("loop_expression", "'outer"));
    let inner = looped("while_expression", "while");
    let context = |node: u32, leaves: bool| Some(LoopContext { node, leaves });
    let cases = [
        ("stop_one()", context(for_loop, true)),
        ("keep_one()", context(for_loop, false)),
        ("items.iter()", None),
        ("nested_exit()", context(inner, true)),
        ("nested_stay()", context(inner, true)),
        ("spin()", context(inner, false)),
        ("waiting()", context(inner, false)),
        ("in_block()", context(outer, false)),
        ("use_it(x)", context(outer, false)),
        ("on_none()", context(outer, true)),
        ("deep()", context(outer, true)),
        ("in_closure(i)", None),
        ("after()", None),
    ];
    for (call, expected) in cases {
        assert_eq!(around(call), expected, "{call}");
    }
}
