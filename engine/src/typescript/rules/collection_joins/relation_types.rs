//! `relation-types.mts`: what the compiler says about ORM relations. A property is a to-many relation when its
//! declared type is an array or a `Collection`, looked for through `Ref`, `Reference` and `Promise` wrappers; the
//! entity a find returns is the element of its awaited list, tuple or `rows`.
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::{Signature, Symbol, Type};
use crate::typescript::types::tables::{kind, type_flags};
use serde_json::json;

const COLLECTIONS: [&str; 2] = ["Collection", "LoadedCollection"];
const WRAPPERS: [&str; 5] = ["Ref", "Reference", "IdentifiedReference", "LoadedReference", "Promise"];
const MAX_UNWRAP: usize = 4;
const NULLISH: u32 = type_flags::NULL | type_flags::UNDEFINED | type_flags::VOID;

#[derive(Clone)]
pub struct Relation {
    pub many: bool,
    pub target: Option<Type>,
}

/// The relations a query joins, by dotted path, in the order a JavaScript `Map` keeps them: a key set again keeps
/// its first place and takes the new value.
#[derive(Default)]
pub struct Joined(pub Vec<(String, bool)>);

impl Joined {
    pub fn set(&mut self, key: String, many: bool) {
        match self.0.iter_mut().find(|(known, _)| *known == key) {
            Some(entry) => entry.1 = many,
            None => self.0.push((key, many)),
        }
    }
}

fn is_nested(outer: &str, inner: &str) -> bool {
    inner.strip_prefix(outer).is_some_and(|rest| rest.starts_with('.'))
}

/// `crossedCollections`: two joined to-many relations where neither is nested in the other.
pub fn crossed_collections(joined: &Joined) -> Option<(String, String)> {
    let collections: Vec<&String> = joined.0.iter().filter(|(_, many)| *many).map(|(key, _)| key).collect();
    collections.iter().enumerate().find_map(|(index, first)| {
        let second = collections[index + 1..]
            .iter()
            .find(|other| !(is_nested(first, other) || is_nested(other, first)))?;
        Some(((*first).clone(), (*second).clone()))
    })
}

/// `getTypeAtLocation` of a node of the file; refuses the file when the compiler gives no type.
pub fn type_of_node(types: &mut Types, node: Node) -> Option<Type> {
    let found = types.type_at(node.start(), node.end());
    if found.is_none() {
        types.refuse("the compiler has no type for an expression of a query");
    }
    found
}

/// `getTypeAtLocation` of a call: asked by the call's kind, since a call statement without a semicolon has the
/// statement's extent.
fn type_of_call(types: &mut Types, call: Node) -> Option<Type> {
    let found = types
        .handle_at(Some(kind::CALL_EXPRESSION), call.start(), call.end())
        .and_then(|handle| types.type_at_handle(&handle));
    if found.is_none() {
        types.refuse("the compiler has no type for a query call");
    }
    found
}

fn type_arguments(types: &mut Types, kind: &Type) -> Vec<Type> {
    if kind.target.is_none() {
        Vec::new()
    } else {
        types.type_arguments(kind)
    }
}

/// The name of the type's alias, else of its symbol.
pub fn name_of(types: &mut Types, kind: &Type) -> Option<String> {
    if kind.alias_symbol.is_some() {
        return types.alias_name(kind);
    }
    kind.symbol?;
    types.symbol(kind).map(|symbol| symbol.name.clone())
}

fn parts(types: &mut Types, kind: &Type) -> Vec<Type> {
    types.parts(kind).to_vec()
}

fn first_argument(types: &mut Types, kind: &Type) -> Option<Type> {
    types
        .alias_arguments(kind)
        .into_iter()
        .next()
        .or_else(|| type_arguments(types, kind).into_iter().next())
}

fn part_relation(types: &mut Types, part: &Type) -> Option<Relation> {
    if types.is_array_type(part) {
        return Some(Relation {
            many: true,
            target: type_arguments(types, part).into_iter().next(),
        });
    }
    let name = name_of(types, part)?;
    COLLECTIONS.contains(&name.as_str()).then(|| Relation {
        many: true,
        target: first_argument(types, part),
    })
}

fn unwrapped_part(types: &mut Types, part: &Type) -> Option<Type> {
    let name = name_of(types, part)?;
    if WRAPPERS.contains(&name.as_str()) {
        first_argument(types, part)
    } else {
        None
    }
}

fn relation_of(types: &mut Types, declared: &Type) -> Option<Relation> {
    let mut plain = types.non_nullable(declared)?;
    let mut pending = 1;
    loop {
        let members = parts(types, &plain);
        if let Some(found) = members.iter().find_map(|part| part_relation(types, part)) {
            return Some(found);
        }
        let inner = members.iter().find_map(|part| unwrapped_part(types, part));
        match inner {
            Some(inner) if pending <= MAX_UNWRAP => {
                pending += 1;
                plain = types.non_nullable(&inner)?;
            }
            _ => {
                return Some(Relation {
                    many: false,
                    target: members.into_iter().next(),
                });
            }
        }
    }
}

/// `declaredType`: the type written on the property's first declaration, else the type of the declaration.
fn declared_type(types: &mut Types, symbol: &Symbol) -> Option<Type> {
    let Some(declaration) = symbol
        .value_declaration
        .clone()
        .or_else(|| symbol.declarations.first().cloned())
    else {
        return types.type_of_symbol(symbol);
    };
    let (index, _, path) = parse_handle(&declaration)?;
    let path = path.to_string();
    let table = types.table_of(&path)?;
    match table.child(index, "type") {
        Some(written) => types.type_from_node(&table.handle(written, &path)),
        None => types.type_at_handle(&declaration),
    }
}

/// `relationNamed`: the relation a property of the owner type declares.
pub fn relation_named(types: &mut Types, owner: Option<&Type>, name: &str) -> Option<Relation> {
    let symbol = types.property(owner?, name)?;
    let declared = declared_type(types, &symbol)?;
    relation_of(types, &declared)
}

/// `relationsTo`: the owner's properties whose relation targets the symbol of `target`.
pub fn relations_to(types: &mut Types, owner: Option<&Type>, target: Option<&Type>) -> Vec<(String, Relation)> {
    let (Some(owner), Some(wanted)) = (owner, target.and_then(|target| target.symbol)) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for symbol in types.properties(owner) {
        let relation = declared_type(types, &symbol).and_then(|declared| relation_of(types, &declared));
        if let Some(relation) =
            relation.filter(|relation| relation.target.as_ref().and_then(|target| target.symbol) == Some(wanted))
        {
            found.push((symbol.name.clone(), relation));
        }
    }
    found
}

/// `typeArgumentOf`: the first type argument of the call's non-nullable type.
pub fn type_argument_of(types: &mut Types, call: Node) -> Option<Type> {
    let found = type_of_call(types, call)?;
    let plain = types.non_nullable(&found)?;
    type_arguments(types, &plain).into_iter().next()
}

/// `instanceOf`: what the first construct signature of the node's type returns.
pub fn instance_of(types: &mut Types, node: Node) -> Option<Type> {
    let found = type_of_node(types, node)?;
    let signatures: Option<Vec<Signature>> = types.about(
        "getSignaturesOfType:construct-list",
        found.id,
        json!({ "type": found.id, "kind": 1 }),
    );
    let signature = signatures.unwrap_or_default().into_iter().next()?;
    types.return_type(&signature)
}

fn inner_list(types: &mut Types, plain: &Type) -> Option<Type> {
    if types.is_tuple_type(plain) {
        return type_arguments(types, plain).into_iter().next();
    }
    let rows = types.property(plain, "rows")?;
    types.type_of_symbol(&rows)
}

fn list_element(types: &mut Types, list: Type) -> Option<Type> {
    let mut current = list;
    let mut pending = 1;
    loop {
        let plain = types.non_nullable(&current)?;
        if types.is_array_type(&plain) {
            return type_arguments(types, &plain).into_iter().next();
        }
        match inner_list(types, &plain) {
            Some(inner) if pending <= MAX_UNWRAP => {
                pending += 1;
                current = inner;
            }
            _ => return parts(types, &plain).into_iter().next(),
        }
    }
}

/// `resultEntity`: the entity of the rows a find call resolves to. The compiler's API has no `getAwaitedType`, so
/// the awaited members stand for it: one member left after `null` and `undefined` is listed as `getNonNullableType`
/// would leave it, and of several, the first stands for the union, as `parts(plain)[0]` takes it.
pub fn result_entity(types: &mut Types, call: Node) -> Option<Type> {
    let found = type_of_call(types, call)?;
    let mut kept: Vec<Type> = Vec::new();
    for part in types.awaited_parts(&found) {
        if part.flags & NULLISH == 0 && kept.iter().all(|known| known.id != part.id) {
            kept.push(part);
        }
    }
    if kept.len() == 1 {
        list_element(types, kept.remove(0))
    } else {
        kept.into_iter().next()
    }
}

/// `declaringFile`: the file that declares the signature the call resolves to, when it lies in one of these packages.
pub fn declaring_file(types: &mut Types, call: Node, packages: &[&str]) -> Option<String> {
    let declaration = types.resolved_declaration(kind::CALL_EXPRESSION, call.start(), call.end())?;
    let (_, _, path) = parse_handle(&declaration)?;
    let normalized = path.replace('\\', "/");
    packages
        .iter()
        .any(|name| normalized.contains(&format!("/node_modules/{name}/")))
        .then_some(normalized)
}

/// `declaredInPackage`: the signature the call resolves to is declared in one of these packages.
pub fn declared_in_package(types: &mut Types, call: Node, packages: &[&str]) -> bool {
    declaring_file(types, call, packages).is_some()
}

/// `joinPaths`: each dotted path's relations from the root entity, keyed by the path so far.
pub fn join_paths(types: &mut Types, root: Option<Type>, paths: &[Vec<String>]) -> Joined {
    let mut joined = Joined::default();
    for segments in paths {
        let (mut key, mut owner) = (String::new(), root.clone());
        for segment in segments {
            let Some(relation) = relation_named(types, owner.as_ref(), segment) else {
                break;
            };
            key = if key.is_empty() {
                segment.clone()
            } else {
                format!("{key}.{segment}")
            };
            joined.set(key.clone(), relation.many);
            owner = relation.target;
        }
    }
    joined
}
