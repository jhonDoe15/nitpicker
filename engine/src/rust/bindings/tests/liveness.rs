use super::{binding, file, node};
use crate::rust::bindings::End;
use crate::rust::rules::support::View;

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
    assert_eq!(
        inner.end,
        view.nodes[node(&view, "block", "{\n        let inner") as usize].end
    );
    assert!(binding(&facts, "m", 0).live.is_none());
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
