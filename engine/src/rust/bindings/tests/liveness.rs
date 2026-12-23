use super::{binding, file, node};
use crate::rust::bindings::{Bindings, Edition, End, Guard, UNRESOLVED_EDITION};
use crate::rust::rules::support::View;
use crate::rust::tree::RustTree;

const FLOWS: &str = r#"
async fn flows(m: &Mutex<u8>, other: &Mutex<u8>) {
    let dropped = m.lock().unwrap();
    drop(dropped);
    first().await;
    let held = m.lock().unwrap();
    second().await;
    let moved = m.lock().unwrap();
    consume(moved);
    let shadowed = m.lock().unwrap();
    let shadowed = take(shadowed);
    third().await;
    let kept = m.lock().unwrap();
    let kept = kept.len();
    fourth().await;
    let mut again = m.lock().unwrap();
    again = other.lock().unwrap();
    {
        let inner = m.lock().unwrap();
    }
    fifth().await;
    let late = m.lock().unwrap();
    consume(late, sixth().await);
    let given = m.lock().unwrap();
    if ready() { drop(given); }
    seventh().await;
    let returned = m.lock().unwrap();
    return returned;
}
"#;

#[test]
fn let_values_live_to_their_block_end_drop_move_or_reassignment() {
    let source = file(FLOWS);
    let view = View::of(&source);
    let facts = view.bindings();
    let call = |text: &str| node(&view, "call_expression", text);
    let ends = [
        ("dropped", End::Dropped(call("drop(dropped)"))),
        ("held", End::Block),
        ("moved", End::Moved(call("consume(moved)"))),
        ("shadowed", End::Moved(call("take(shadowed)"))),
        ("kept", End::Block),
        ("again", End::Reassigned(node(&view, "assignment_expression", "again"))),
        ("inner", End::Block),
        ("late", End::Moved(call("consume(late"))),
        ("given", End::Dropped(call("drop(given)"))),
        ("returned", End::Moved(node(&view, "return_expression", "return"))),
    ];
    for (name, end) in ends {
        let live = binding(&facts, name, 0).live.clone().expect(name);
        assert_eq!(live.by, end, "{name}");
    }
    let inner = binding(&facts, "inner", 0).live.clone().expect("inner");
    assert_eq!(inner.end, view.nodes[node(&view, "block", "{\n        let inner") as usize].end);
    assert!(binding(&facts, "m", 0).live.is_none());
}

#[test]
fn a_guard_is_alive_at_an_await_only_when_nothing_ended_it_before() {
    let source = file(FLOWS);
    let view = View::of(&source);
    let facts = view.bindings();
    let awaited = |text: &str| node(&view, "await_expression", text);
    let alive = |name: &str, at: &str| facts.alive_at(binding(&facts, name, 0), awaited(at));
    assert!(!alive("dropped", "first()"), "dropped before the await");
    assert!(alive("held", "second()"));
    assert!(!alive("shadowed", "third()"), "moved by the shadowing value");
    assert_eq!(binding(&facts, "shadowed", 1).hint.guard(), None);
    assert!(alive("kept", "fourth()"), "a shadowed value is not dropped");
    assert_eq!(binding(&facts, "kept", 1).hint.guard(), None);
    assert!(!alive("inner", "fifth()"), "dropped at the end of its block");
    assert!(alive("late", "sixth()"), "moved only once the call's arguments are done");
    assert!(!alive("given", "seventh()"), "a drop in a branch may have ended it");
    assert!(!alive("m", "first()"), "parameters have no live range");
}

#[test]
fn a_shadowed_name_reads_the_new_binding_from_its_let_on() {
    let source = file(FLOWS);
    let view = View::of(&source);
    let facts = view.bindings();
    let kept = super::nodes(&view, "identifier", "kept");
    let read = |at: usize| facts.resolve(kept[at]).map(|binding| binding.node);
    assert_eq!(kept.len(), 3);
    assert_eq!(read(2), Some(kept[0]), "the shadowing value reads the old binding");
    assert_eq!(facts.declared(kept[1]).map(|binding| binding.node), Some(kept[1]));
}

const TEMPORARIES: &str = r#"
fn temps(m: &Mutex<Vec<u8>>, c: &RefCell<Option<u8>>) {
    m.lock().unwrap().push(1);
    let n = m.lock().unwrap().len();
    match m.lock().unwrap().first() { Some(_) => work(), None => {} }
    if let Some(v) = c.borrow().as_ref() { work(); } else { other(); }
    if m.lock().unwrap().is_empty() { work(); }
    while let Some(x) = m.lock().unwrap().pop() { work(); }
    let _ = m.lock().unwrap();
    let extended = &m.lock().unwrap();
    let bound = m.lock().unwrap();
    let mut assigned = m.lock().unwrap();
    assigned = m.lock().unwrap();
    let close = || m.lock().unwrap().capacity();
    (m.lock()?).len()
}
"#;

/// Where each guard temporary of the fixture ends under an edition.
fn temporary_ends(edition: Edition) -> (Vec<usize>, Vec<usize>) {
    let source = file(TEMPORARIES);
    let view = View::of(&source);
    let facts = Bindings::of(&view, RustTree::shared(&source), edition);
    let end = |kind: &str, text: &str| view.nodes[node(&view, kind, text) as usize].end;
    let condition = node(&view, "if_expression", "if let");
    let block = view.field(condition, "consequence").expect("block");
    let body = view.field(node(&view, "function_item", "fn temps"), "body").expect("body");
    let if_let = match edition {
        Edition::E2024 => view.nodes[block as usize].end,
        Edition::E2021 => view.nodes[condition as usize].end,
    };
    let expected = vec![
        end("expression_statement", "m.lock().unwrap().push"),
        end("let_declaration", "let n"),
        end("match_expression", "match"),
        if_let,
        end("call_expression", "m.lock().unwrap().is_empty()"),
        end("while_expression", "while let"),
        end("let_declaration", "let _"),
        view.nodes[body as usize].end,
        end("call_expression", "m.lock().unwrap().capacity()"),
        view.nodes[body as usize].end,
    ];
    (facts.temporaries().iter().map(|temporary| temporary.live.end).collect(), expected)
}

#[test]
fn guard_temporaries_live_to_their_statement_condition_match_or_if_let() {
    for edition in [Edition::E2021, Edition::E2024] {
        let (found, expected) = temporary_ends(edition);
        assert_eq!(found, expected, "{edition:?}");
    }
    assert_eq!(UNRESOLVED_EDITION, Edition::E2024);
    let source = file(TEMPORARIES);
    let view = View::of(&source);
    let facts = view.bindings();
    let borrowed = &facts.temporaries()[3];
    assert_eq!((borrowed.guard, borrowed.of.as_str()), (Guard::Ref, "&RefCell<std::option::Option<u8>>"));
    assert_eq!(borrowed.live.start, view.nodes[borrowed.node as usize].start);
    assert_eq!(view.text(borrowed.node), "c.borrow()");
}
