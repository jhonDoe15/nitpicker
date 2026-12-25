//! The pool a field holds: the one size everything stored in it has, or the bean Spring puts there.
use super::{Pool, Pools, Size, beans, sizes};
use crate::java::bytecode::code::opcodes::{ACONST_NULL, GETFIELD, GETSTATIC, PUTFIELD, PUTSTATIC};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::starts::values;
use std::sync::Arc;

const COMPONENTS: &[&str] = &[
    "/Component;",
    "/Service;",
    "/Repository;",
    "/Controller;",
    "/RestController;",
    "/Configuration;",
];

/// What the module's stores of one field put there.
#[derive(Default)]
struct Stores {
    made: Vec<Pool>,
    /// A constructor or setter parameter, with the name Spring would look for.
    given: Vec<Option<String>>,
    /// Something else, or a later change of the object.
    other: bool,
}

/// The class that declares the field the code names through `owner`.
fn declaring(program: &Program, field: &Member) -> Option<Arc<Loaded>> {
    let mut node = program.index.node(&field.owner)?;
    for _ in 0..16 {
        if node.class.fields.iter().any(|one| one.name == field.name) {
            return Some(node.clone());
        }
        node = program.index.node(node.class.super_name.as_deref()?)?;
    }
    None
}

fn read(pools: &Pools, method: &MethodFlow, at: usize, stores: &mut Stores) {
    let origins = Origins::new(method);
    let identity = origins.identity(method.operands(at).last().copied());
    if values::may_be_given(method, &identity) {
        let Some(position) = values::parameter(method, method.operands(at).last().copied()) else {
            stores.other = true;
            return;
        };
        let qualifier = beans::qualified(values::annotations(method, position));
        let slot = method.parameter_slot(position);
        stores.given.push(
            qualifier
                .map(|name| format!("@{name}"))
                .or_else(|| method.local_name(slot, at).map(String::from)),
        );
        return;
    }
    for source in identity.terminals.items() {
        let source = *source as usize;
        let bean = method
            .call(source)
            .and_then(|call| pools.beans.made_by(&call.owner, &call.name, &call.desc));
        match (sizes::made(method, source), bean) {
            (Some(size), _) => stores.made.push(Pool::new(String::new(), size)),
            (None, Some(pool)) => stores.made.push(pool),
            (None, None) => stores.other |= method.opcode(source) != i32::from(ACONST_NULL),
        }
    }
}

/// The stores of the field in its class and the module's subclasses, and the setters called on what it holds.
fn stores(pools: &Pools, program: &Program, home: &Arc<Loaded>, field: &str) -> Stores {
    let mut found = Stores::default();
    let subclass = |node: &&Arc<Loaded>| program.index.is_subtype(&node.class.name, &home.class.name);
    let classes = std::iter::once(home).chain(
        program
            .index
            .project_classes()
            .iter()
            .filter(subclass)
            .filter(|node| node.class.name != home.class.name),
    );
    let same = |member: &Member| {
        *member.name == *field && declaring(program, member).is_some_and(|node| node.class.name == home.class.name)
    };
    for node in classes {
        for at in 0..node.class.methods.len() {
            let method = program.flow(node, at);
            if !method.analyzed() {
                continue;
            }
            let origins = Origins::new(&method);
            for index in 0..method.len() {
                let store = method.is(index, PUTFIELD) || method.is(index, PUTSTATIC);
                if store && method.field(index).is_some_and(|put| same(put)) {
                    read(pools, &method, index, &mut found);
                }
                let setter = method.call(index).is_some_and(|call| call.name.starts_with("set"));
                if setter {
                    let held = origins.identity(method.receiver(index)).terminals;
                    found.other |= held.items().iter().any(|source| {
                        let source = *source as usize;
                        let load = method.is(source, GETFIELD) || method.is(source, GETSTATIC);
                        load && method.field(source).is_some_and(|read| same(read))
                    });
                }
            }
        }
    }
    found
}

fn resolve(pools: &Pools, program: &Program, home: &Arc<Loaded>, field: &str, unknown: Pool) -> Pool {
    let Some(declared) = home.class.fields.iter().find(|one| *one.name == *field) else {
        return unknown;
    };
    let found = stores(pools, program, home, field);
    if found.other {
        return unknown;
    }
    let ends = |annotated: &str| declared.annotations().any(|a| a.desc.ends_with(annotated));
    let qualifier = beans::qualified(declared.annotations());
    let wired = qualifier.is_some() || ends("/Autowired;") || ends("/Inject;");
    let component = home
        .class
        .annotations()
        .any(|a| COMPONENTS.iter().any(|kind| a.desc.ends_with(kind)));
    if found.made.is_empty() && (wired || (component && !found.given.is_empty())) {
        let asked = found.given.first().cloned().flatten();
        if found.given.iter().any(|name| *name != asked) {
            return unknown;
        }
        let pool = match (qualifier, asked) {
            (Some(name), _) => pools.beans.qualified(&name),
            (None, Some(name)) if name.starts_with('@') => pools.beans.qualified(&name[1..]),
            (None, Some(name)) => pools.beans.injected(&name),
            (None, None) if found.given.is_empty() => pools.beans.injected(field),
            (None, None) => None,
        };
        return pool.unwrap_or(unknown);
    }
    let Some(first) = found.made.first().filter(|_| found.given.is_empty() && !wired) else {
        return unknown;
    };
    if found.made.iter().any(|pool| pool != first) {
        return unknown;
    }
    match first.id.is_empty() {
        true => Pool {
            size: first.size,
            ..unknown
        },
        false => first.clone(),
    }
}

pub(super) fn pool(pools: &Pools, program: &Program, field: &Member) -> Pool {
    let unknown = |owner: &str| Pool::new(format!("field:{owner}.{}", field.name), Size::Unknown);
    let Some(home) = declaring(program, field) else {
        return unknown(&field.owner);
    };
    let id = unknown(&home.class.name);
    if let Some(known) = pools.fields.borrow().get(&id.id) {
        return known.clone();
    }
    let found = resolve(pools, program, &home, &field.name, id.clone());
    pools.fields.borrow_mut().insert(id.id, found.clone());
    found
}
