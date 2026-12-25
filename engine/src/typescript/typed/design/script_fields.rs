//! Members a JavaScript file gives a class outside the usual `this.total = 0` of a constructor, in the few
//! forms the Node check and TypeScript 7 read differently. The Node check judges a project that has one.
use super::syntax::{T, accessed_name, enclosing_closure, expression, heritage_clauses, is_access, is_class_like, is_function_value, is_plain_assignment, own_text, this_owner, unwrap};
use super::{At, Cx, Found, documented::is_script};
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::{kind as K, type_flags};
use std::collections::HashSet;

fn has_name(t: T, node: u32, name: &str) -> bool {
    t.kind(node) == K::IDENTIFIER && own_text(t, node) == name
}

fn enclosing_class(t: T, node: u32) -> Option<u32> {
    std::iter::successors(t.parent(node), |above| t.parent(*above)).find(|above| is_class_like(t.kind(*above)))
}

/// The member an assignment writes: `this.total` in `this.total = 0`.
fn written_member(t: T, assignment: u32) -> Option<u32> {
    t.child(assignment, "left").filter(|member| is_plain_assignment(t, *member) && is_access(t.kind(*member)))
}

/// The class an assignment such as `this.total = 0` stands in, with the member it writes.
pub fn field_of_class(t: T, assignment: u32) -> Option<(u32, u32)> {
    let member = written_member(t, assignment).filter(|member| expression(t, *member).is_some_and(|object| t.kind(object) == K::THIS_KEYWORD))?;
    Some((enclosing_class(t, assignment)?, member))
}

/// `const self = this; self.total = 0`: a field of the class in the Node check only.
fn renames_this(t: T, declaration: u32) -> bool {
    let is_this = t.child(declaration, "initializer").is_some_and(|value| t.kind(unwrap(t, value)) == K::THIS_KEYWORD);
    let name = t.child(declaration, "name").filter(|_| is_this && enclosing_class(t, declaration).is_some());
    let (Some(name), Some(place)) = (name.map(|name| own_text(t, name)), enclosing_closure(t, declaration)) else { return false };
    let writes = |node: u32| written_member(t, node).and_then(|member| expression(t, member)).is_some_and(|object| has_name(t, object, &name));
    (declaration..t.count()).take_while(|node| t.pos(*node) < t.end(place)).any(|node| writes(node) && enclosing_closure(t, node) == Some(place))
}

/// `this[KEY] = 0` where the compiler knows the one key: the compilers name the field differently.
fn has_known_key(cx: &mut Cx, t: T, file: u32, member: u32) -> Found<bool> {
    let key = t.child(member, "argumentExpression").filter(|key| matches!(t.kind(*key), K::IDENTIFIER | K::PROPERTY_ACCESS_EXPRESSION | K::ELEMENT_ACCESS_EXPRESSION));
    let Some(key) = key else { return Ok(false) };
    let known = type_flags::STRING_OR_NUMBER_LITERAL_OR_UNIQUE | type_flags::ENUM_LITERAL;
    Ok(cx.type_at(At { file, node: key })?.is_some_and(|kind| kind.flags & known != 0))
}

/// The class or function a statement such as `Cart.prototype.total = 0` adds a member to.
fn extended_name(t: T, member: u32) -> Option<String> {
    let prototype = Some(member).filter(|member| is_access(t.kind(*member))).and_then(|member| expression(t, member)).map(|object| unwrap(t, object))?;
    let owner = accessed_name(t, prototype).filter(|name| name == "prototype").and_then(|_| expression(t, prototype)).map(|owner| unwrap(t, owner))?;
    accessed_name(t, owner).or_else(|| Some(own_text(t, owner)).filter(|_| t.kind(owner) == K::IDENTIFIER))
}

/// What a class extends: the clause, and the names of the declarations it stands for. `None` when one of them
/// is a constructor function of a JavaScript file, whose members TypeScript 7 does not know.
fn parents(cx: &mut Cx, t: T, file: u32, class: u32) -> Found<Option<Vec<(u32, Vec<String>)>>> {
    let mut found = Vec::new();
    for clause in heritage_clauses(t, class).into_iter().filter(|(implements, _)| !implements).flat_map(|(_, types)| types) {
        let Some(target) = expression(t, clause).map(|target| unwrap(t, target)) else { continue };
        let symbol = cx.symbol(At { file, node: target })?;
        let symbol = cx.follow(symbol)?;
        let mut names = Vec::new();
        for declaration in cx.declarations(symbol.as_deref())? {
            let owner = cx.table(declaration.file);
            let is_function = match owner.kind(declaration.node) {
                K::FUNCTION_DECLARATION | K::BINARY_EXPRESSION => true,
                K::VARIABLE_DECLARATION => is_function_value(&owner, owner.child(declaration.node, "initializer")),
                _ => false,
            };
            if is_function && is_script(cx.path(declaration.file)) {
                return Ok(None);
            }
            names.extend(owner.child(declaration.node, "name").map(|name| own_text(&owner, name)));
        }
        found.push((clause, names));
    }
    Ok(Some(found))
}

fn is_in_constructor(t: T, node: u32) -> bool {
    this_owner(t, node).is_some_and(|owner| t.kind(owner) == K::CONSTRUCTOR)
}

/// A method that assigns a field the class inherits: a field of its own in TypeScript 7 only.
fn assigns_inherited(cx: &mut Cx, t: T, file: u32, class: u32, clauses: &[(u32, Vec<String>)]) -> Found<bool> {
    let end = t.end(class);
    let fields = (class..t.count()).take_while(|node| t.pos(*node) < end).filter_map(|node| field_of_class(t, node).filter(|(owner, _)| *owner == class).map(|(_, member)| (node, member)));
    let assigned: Vec<(u32, String)> = fields.filter_map(|(node, member)| accessed_name(t, member).map(|name| (node, name))).collect();
    let own: HashSet<String> = t.listed(class, "members").into_iter().filter_map(|member| t.child(member, "name")).map(|name| own_text(t, name)).collect();
    for (clause, _) in clauses {
        let Some(kind) = cx.type_at(At { file, node: *clause })? else { continue };
        for (_, name) in assigned.iter().filter(|(node, name)| !own.contains(name) && !is_in_constructor(t, *node)) {
            if cx.has_property(&kind, name)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// `this.total = void 0`, which declares no field in the JavaScript compiler.
fn assigns_nothing(t: T, assignment: u32) -> bool {
    t.child(assignment, "right").is_some_and(|value| t.kind(value) == K::VOID_EXPRESSION)
}

/// `/** @type {number} */ this.total;`, a field that TypeScript 7 sometimes leaves out.
fn only_names_field(t: T, tag: u32) -> bool {
    let statement = t.parent(tag).and_then(|comment| t.parent(comment)).filter(|host| t.kind(*host) == K::EXPRESSION_STATEMENT);
    statement.and_then(|statement| expression(t, statement)).is_some_and(|member| is_access(t.kind(member)) && enclosing_class(t, member).is_some())
}

fn has_differing_form(cx: &mut Cx, t: T, file: u32) -> Found<bool> {
    for node in ROOT..t.count() {
        let differs = match t.kind(node) {
            K::VARIABLE_DECLARATION => renames_this(t, node),
            K::JS_DOC_TYPE_TAG => only_names_field(t, node),
            K::BINARY_EXPRESSION => match field_of_class(t, node) {
                Some((_, member)) => assigns_nothing(t, node) || has_known_key(cx, t, file, member)?,
                None => false,
            },
            _ => false,
        };
        if differs {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The first file with a class whose members the compilers read differently. A member put on a prototype
/// counts for the class of that name in the script, and for the classes of any file that extend it.
pub fn differing_file(cx: &mut Cx, files: &[u32]) -> Found<Option<u32>> {
    let scripts: Vec<u32> = files.iter().copied().filter(|file| is_script(cx.path(*file))).collect();
    if scripts.is_empty() {
        return Ok(None);
    }
    let mut classes = HashSet::new();
    for file in files {
        let table = cx.table(*file);
        let script = scripts.contains(file);
        for class in (ROOT..table.count()).filter(|node| is_class_like(table.kind(*node))) {
            let Some(parents) = parents(cx, &table, *file, class)? else { return Ok(Some(*file)) };
            if script && assigns_inherited(cx, &table, *file, class, &parents)? {
                return Ok(Some(*file));
            }
            classes.extend(table.child(class, "name").filter(|_| script).map(|name| own_text(&table, name)));
            classes.extend(parents.into_iter().flat_map(|(_, names)| names));
        }
    }
    for file in scripts {
        let table = cx.table(file);
        let extends = (ROOT..table.count()).any(|node| extended_name(&table, node).is_some_and(|name| classes.contains(&name)));
        if extends || has_differing_form(cx, &table, file)? {
            return Ok(Some(file));
        }
    }
    Ok(None)
}
