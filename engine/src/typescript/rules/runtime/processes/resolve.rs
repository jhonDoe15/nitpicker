//! The scope lookups the process rules make: `referencesOf` of `constant-resolution.mts` and `wrappedExpression`
//! of `syntax-views.mts`, over the ESTree view.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::catch_names::variable_references;
use crate::typescript::rules::support::scope::Reference;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type Entry = (u32, bool, bool, bool);

struct Cache {
    key: (usize, usize, usize, usize, u32),
    named: Vec<(u32, SymbolId)>,
    by_symbol: HashMap<SymbolId, Rc<Vec<Entry>>>,
}

thread_local! {
    static CACHE: RefCell<Option<Cache>> = const { RefCell::new(None) };
}

/// Forgets what the lookups of the previous file left.
pub fn forget_references() {
    CACHE.with(|cache| *cache.borrow_mut() = None);
}

/// The names `references_with_types` adds to `variable.references`: the entity of `import x = name` and the
/// parameter name of a type predicate, with the variable each resolves to.
fn type_names<'v>(env: Env<'_, '_, 'v>, anchor: Node<'v>) -> Vec<(u32, SymbolId)> {
    let mut found = Vec::new();
    for node in anchor.view.nodes() {
        let named = if node.is("TSImportEqualsDeclaration") {
            let mut entity = node.node("moduleReference");
            while let Some(qualified) = entity.filter(|entity| entity.is("TSQualifiedName")) {
                entity = qualified.node("left");
            }
            entity
        } else if node.is("TSTypePredicate") {
            node.node("parameterName")
        } else {
            None
        };
        let Some(identifier) = named.filter(|named| named.is("Identifier")) else {
            continue;
        };
        let resolved = identifier
            .name()
            .and_then(|name| env.scopes.variable_by_name(&name, identifier.start()));
        if let Some(symbol) = resolved {
            found.push((identifier.index, symbol));
        }
    }
    found
}

/// `variable.references` of a symbol, as `Scopes::references_with_types` lists them, computed once per symbol and
/// file. `anchor` is any node of the file.
pub fn symbol_references<'v>(env: Env<'_, '_, 'v>, anchor: Node<'v>, symbol: SymbolId) -> Vec<Reference<'v>> {
    let key = (
        std::ptr::from_ref(env.scopes) as usize,
        std::ptr::from_ref(anchor.view) as usize,
        env.source.as_ptr() as usize,
        env.source.len(),
        anchor.view.program().end(),
    );
    let entries = CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.as_ref().is_none_or(|cache| cache.key != key) {
            *slot = Some(Cache {
                key,
                named: type_names(env, anchor),
                by_symbol: HashMap::new(),
            });
        }
        let cache = slot.as_mut()?;
        if let Some(found) = cache.by_symbol.get(&symbol) {
            return Some(Rc::clone(found));
        }
        let mut found: Vec<Reference> = env.scopes.references(symbol);
        found.extend(
            cache
                .named
                .iter()
                .filter(|(_, named)| *named == symbol)
                .map(|(index, _)| Reference {
                    identifier: anchor.view.at(*index),
                    read: false,
                    write: false,
                    as_type: true,
                }),
        );
        found.sort_by_key(|reference| reference.identifier.start());
        let entries: Rc<Vec<Entry>> = Rc::new(
            found
                .iter()
                .map(|reference| {
                    (
                        reference.identifier.index,
                        reference.read,
                        reference.write,
                        reference.as_type,
                    )
                })
                .collect(),
        );
        cache.by_symbol.insert(symbol, Rc::clone(&entries));
        Some(entries)
    });
    entries
        .map(|entries| {
            entries
                .iter()
                .map(|(index, read, write, as_type)| Reference {
                    identifier: anchor.view.at(*index),
                    read: *read,
                    write: *write,
                    as_type: *as_type,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `referencesOf`: the references of the variable a name has at a node, empty when no variable has it.
pub fn references_of<'v>(env: Env<'_, '_, 'v>, node: Node<'v>, name: &str) -> Vec<Reference<'v>> {
    env.scopes
        .variable_by_name(name, node.start())
        .map(|symbol| variable_references(env, node, symbol))
        .unwrap_or_default()
}

/// `wrappedExpression`: what a wrapper of one of the kinds wraps.
pub fn wrapped_expression<'v>(node: Node<'v>, kinds: &[&str]) -> Option<Node<'v>> {
    if !kinds.contains(&node.kind()) {
        return None;
    }
    if node.is("AwaitExpression") {
        node.node("argument")
    } else {
        node.node("expression")
    }
}
