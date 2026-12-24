//! The listeners of the project's events: `.on` and its likes on an emitter, and `@OnEvent` methods of NestJS.
use super::runners::function_of;
use crate::typescript::rules::effects::callees::declarations::resolved_symbol;
use crate::typescript::rules::effects::callees::implementations::project_files;
use crate::typescript::rules::effects::callees::test_sources::TestSources;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::kind as k;
use std::collections::HashMap;
use std::rc::Rc;

const REGISTERING: [&str; 4] = ["on", "once", "addListener", "prependListener"];
const NEST_EMITTER: &str = "EventEmitter2";

/// Listener handles by the emitter's symbol (none for NestJS's event bus) and the event's name.
pub type Listeners = HashMap<(Option<u64>, String), Vec<String>>;

fn literal(node: Option<At>) -> Option<String> {
    node.filter(|node| node.is(k::STRING_LITERAL))
        .and_then(|node| node.text())
}

/// `emitter.method('event', ..)`: the emitter, the method and the event's name.
fn event_call(call: &At) -> Option<(At, String, String)> {
    let access = call
        .child("expression")
        .filter(|access| access.is(k::PROPERTY_ACCESS_EXPRESSION))?;
    let method = access.child("name")?.text()?;
    let event = literal(call.listed("arguments").into_iter().next())?;
    Some((access.child("expression")?, method, event))
}

fn emitter_symbol(types: &mut Types, emitter: &At) -> Option<u64> {
    let name = if emitter.is(k::PROPERTY_ACCESS_EXPRESSION) {
        emitter.child("name")?
    } else {
        emitter.clone()
    };
    resolved_symbol(types, &name)
}

fn registered(types: &mut Types, node: &At, found: &mut Listeners) {
    if node.is(k::CALL_EXPRESSION) {
        let Some((emitter, method, event)) = event_call(node) else {
            return;
        };
        if !REGISTERING.contains(&method.as_str()) {
            return;
        }
        let Some(listener) = node
            .listed("arguments")
            .get(1)
            .and_then(|value| function_of(types, value))
        else {
            return;
        };
        let Some(symbol) = emitter_symbol(types, &emitter) else {
            return;
        };
        found.entry((Some(symbol), event)).or_default().push(listener.handle());
    } else if node.is(k::METHOD_DECLARATION) {
        let decorators = node
            .listed("modifiers")
            .into_iter()
            .filter(|modifier| modifier.is(k::DECORATOR));
        for call in decorators.filter_map(|decorator| decorator.child("expression")) {
            let named = call.child("expression").and_then(|name| name.identifier()).as_deref() == Some("OnEvent");
            let event = literal(call.listed("arguments").into_iter().next()).filter(|_| named);
            if let Some(event) = event {
                found.entry((None, event)).or_default().push(node.handle());
            }
        }
    }
}

pub fn index(types: &mut Types, tests: &TestSources) -> Listeners {
    let mut found = Listeners::new();
    for (file, _) in project_files(types, tests) {
        let kept = types.session.has_table(&file) || file == types.file();
        let Some(table) = types.table_of(&file) else { continue };
        let mentioned = ["on(", "once(", "Listener(", "OnEvent("]
            .iter()
            .any(|word| table.node_text(ROOT).contains(word));
        if mentioned {
            let mut pending = vec![At {
                table,
                path: Rc::from(file.as_str()),
                index: ROOT,
            }];
            while let Some(node) = pending.pop() {
                registered(types, &node, &mut found);
                pending.extend(node.children().into_iter().rev());
            }
        }
        if !kept {
            types.session.release_table(&file);
        }
    }
    found
}

/// The listeners an `emit` call runs.
pub fn emitted(types: &mut Types, listeners: &mut dyn FnMut(&mut Types) -> Rc<Listeners>, call: &At) -> Vec<At> {
    let Some((emitter, method, event)) = event_call(call) else {
        return Vec::new();
    };
    if method != "emit" || types.is_thenable_at(&call.handle()) {
        return Vec::new();
    }
    let nest = types
        .type_declaration(&emitter.handle())
        .and_then(|declaration| At::of(types, &declaration));
    let nest = nest.and_then(|class| class.child("name")?.text()).as_deref() == Some(NEST_EMITTER);
    let owner = if nest { None } else { emitter_symbol(types, &emitter) };
    if !nest && owner.is_none() {
        return Vec::new();
    }
    let handles = listeners(types).get(&(owner, event)).cloned().unwrap_or_default();
    handles.iter().filter_map(|handle| At::of(types, handle)).collect()
}
