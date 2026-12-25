use super::{file, node};
use crate::rust::bindings::LoopContext;
use crate::rust::rules::support::View;

const BODIES: &str = r#"
async fn outer(items: Vec<u8>) {
    let returned = async move { nested().await; };
    items.iter().for_each(|item| inline(item));
    let lazy = async |x: u8| { later(x).await };
    fn helper() { in_helper(); }
    own().await;
}
"#;

#[test]
fn each_node_belongs_to_its_innermost_function_closure_or_async_block() {
    let source = file(BODIES);
    let view = View::of(&source);
    let facts = view.bindings();
    let around = |text: &str| {
        facts
            .body(node(&view, "call_expression", text))
            .map(|body| (view.kind(body.node), body.is_async, body.is_async_function))
    };
    assert_eq!(around("own()"), Some(("function_item", true, true)));
    assert_eq!(around("nested()"), Some(("async_block", true, false)));
    assert_eq!(around("in_helper()"), Some(("function_item", false, false)));
    assert_eq!(around("inline(item)"), Some(("closure_expression", false, false)));
    assert_eq!(around("later(x)"), Some(("closure_expression", true, false)));
    assert!(facts.body(0).is_none());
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
