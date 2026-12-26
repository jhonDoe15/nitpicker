//! The fix Error Prone offers where the deep tree sits in a chain of calls on a `Builder` that ends in a `build...()`
//! call returned or assigned to a static field: the chain becomes statements on a `builder` variable. Error Prone reads
//! the types of the trees from the reported one up; the engine works them out the same way, and leaves the check to
//! Error Prone where it cannot tell a type or where Error Prone's fix throws.
use super::super::Context;
use super::super::assert_throws_types::generic_scope;
use super::super::fixes::Fix;
use super::Slot;
use crate::engine::source::{children, parent};
use crate::java::types::model::Type;
use std::fmt::Write as _;
use tree_sitter::Node;

/// What the fix comes to.
pub enum Built {
    /// No fix: the plain message.
    Plain,
    Fixed(Fix),
    /// The engine cannot tell, or Error Prone's fix throws on the chain.
    Unknown,
}

/// The javac kinds whose trees are expressions (javac's `JCExpression`, type trees too) and may have a class type;
/// the other expressions are literals, operators, arrays and primitive types.
const TYPED: [&str; 21] = [
    "IDENTIFIER",
    "MEMBER_SELECT",
    "METHOD_INVOCATION",
    "NEW_CLASS",
    "PARENTHESIZED",
    "TYPE_CAST",
    "CONDITIONAL_EXPRESSION",
    "ASSIGNMENT",
    "LAMBDA_EXPRESSION",
    "MEMBER_REFERENCE",
    "ARRAY_ACCESS",
    "SWITCH_EXPRESSION",
    "ANNOTATION",
    "TYPE_ANNOTATION",
    "ANNOTATED_TYPE",
    "PARAMETERIZED_TYPE",
    "UNION_TYPE",
    "INTERSECTION_TYPE",
    "UNBOUNDED_WILDCARD",
    "EXTENDS_WILDCARD",
    "SUPER_WILDCARD",
];

/// The simple name of the element of a type, as `Type.asElement().getSimpleName()` gives it.
fn simple_name(kind: &Type) -> Option<String> {
    match kind {
        Type::Class(name, _) => name.rsplit(['.', '$']).next().map(str::to_string),
        Type::Variable(name) => Some(name.clone()),
        Type::Primitive(name) => Some((*name).to_string()),
        Type::Array(_) => Some("Array".to_string()),
        Type::Null => Some(String::new()),
        Type::Wildcard | Type::Bounded(..) => None,
    }
}

struct Chain<'c, 't> {
    context: &'c Context<'c>,
    slots: &'c [Slot<'t>],
    path: Vec<usize>,
}

impl<'t> Chain<'_, 't> {
    /// The type of an expression node: its value's type, or the class a type name stands for.
    fn type_of(&self, node: Node<'t>) -> Option<Type> {
        if node.kind() == "object_creation_expression" && children(node).iter().any(|part| part.kind() == "class_body")
        {
            return Some(Type::Null);
        }
        let resolver = self.context.resolver;
        resolver.type_of(node).or_else(|| match node.kind() {
            "type_identifier" | "scoped_type_identifier" | "generic_type" => resolver.type_node(node),
            "identifier" | "field_access" => {
                let written: String = self.context.text(node).chars().filter(|c| !c.is_whitespace()).collect();
                resolver
                    .class_name(node, &written)
                    .filter(|name| resolver.index.has(name))
                    .map(|name| Type::class(&name))
            }
            _ => None,
        })
    }

    /// `ASTHelpers.getResultType` of the tree at a place of the path: `Ok(None)` for a tree that is no expression or has
    /// no class type, `Err` where the engine cannot tell.
    fn result(&self, at: usize) -> Result<Option<Type>, ()> {
        let slot = &self.slots[self.path[at]];
        if !TYPED.contains(&slot.kind) {
            return Ok(None);
        }
        let above = self.path.get(at + 1).map(|index| &self.slots[*index]);
        let invoked = above
            .filter(|above| above.kind == "METHOD_INVOCATION")
            .and_then(|above| above.node);
        let selects = match (slot.kind, slot.node, invoked) {
            ("MEMBER_SELECT", None, Some(_)) => true,
            ("IDENTIFIER", Some(node), Some(call)) => {
                call.child_by_field_name("name") == Some(node) && call.child_by_field_name("object").is_none()
            }
            _ => false,
        };
        let node = if selects { invoked } else { slot.node };
        node.and_then(|node| self.type_of(node)).map(Some).ok_or(())
    }

    fn is_builder(&self, at: usize) -> Result<bool, ()> {
        Ok(match self.result(at)? {
            Some(kind) => simple_name(&kind).ok_or(())? == "Builder",
            None => false,
        })
    }

    /// The node `above` levels further up the path than `at`.
    fn around(&self, at: usize, above: usize) -> Result<&Slot<'t>, ()> {
        let slot = self.path.get(at + above).and_then(|slot| self.slots.get(*slot));
        slot.ok_or(())
    }
}

/// `ASTHelpers.getReceiver`: `Err` where it throws.
fn receiver(node: Node) -> Result<Option<Node>, ()> {
    match node.kind() {
        "method_invocation" => Ok(node.child_by_field_name("object")),
        "field_access" => Ok(node.child_by_field_name("object")),
        "method_reference" => Ok(node.named_child(0)),
        _ => Err(()),
    }
}

/// A type the engine prints as javac does: no type variables or wildcards, and type arguments only outside generic
/// declarations, where the engine reads a type variable as its bound.
pub(in crate::java::errorprone) fn printable(kind: &Type, at: Node) -> bool {
    fn plain(kind: &Type) -> bool {
        match kind {
            Type::Class(name, arguments) => !name.contains('&') && arguments.iter().all(plain),
            Type::Array(element) => plain(element),
            Type::Primitive(_) => true,
            _ => false,
        }
    }
    let generic = matches!(kind, Type::Class(_, arguments) if !arguments.is_empty()) || matches!(kind, Type::Array(_));
    plain(kind) && !(generic && generic_scope(at))
}

/// Where the first call of the chain gives the type arguments by inference the engine may not share: a diamond, or a
/// generic method called without type arguments, unless it takes no arguments and its type variables are unbounded.
fn inferred(context: &Context, first: Node) -> bool {
    match first.kind() {
        "object_creation_expression" => first
            .child_by_field_name("type")
            .is_some_and(|written| context.text(written).replace(char::is_whitespace, "").ends_with("<>")),
        "method_invocation" if first.child_by_field_name("type_arguments").is_none() => {
            match context.resolver.resolve_call(first) {
                Some(call) => {
                    let unbounded = call
                        .method
                        .type_bounds
                        .iter()
                        .all(|bound| bound.name() == "java.lang.Object");
                    let empty = first
                        .child_by_field_name("arguments")
                        .is_none_or(|list| list.named_child_count() == 0);
                    !call.method.type_parameters.is_empty() && !(unbounded && empty)
                }
                None => true,
            }
        }
        _ => false,
    }
}

/// Where the builder has type arguments: they come from where the engine reads them as javac does, never from a
/// declared wildcard (the engine reads `? extends T` as `T`). The first link is `new X<A>()` or a static generic method
/// returning `Builder<T, ..>` of its own variables; every later call returns the builder of the class's variables.
fn written_arguments(context: &Context, links: &[Node]) -> bool {
    let variables = |kind: &Type| {
        matches!(
            kind,
            Type::Class(_, arguments) if arguments.iter().all(|argument| matches!(argument, Type::Variable(_)))
        )
    };
    let first = links[0];
    let origin = match first.kind() {
        "object_creation_expression" => true,
        "method_invocation" => context.resolver.resolve_call(first).is_some_and(|call| {
            call.method.is_static && !call.method.type_parameters.is_empty() && variables(&call.method.generic_returns)
        }),
        _ => false,
    };
    origin
        && links[1..].iter().all(|link| {
            link.kind() == "method_invocation"
                && context
                    .resolver
                    .resolve_call(*link)
                    .is_some_and(|call| variables(&call.method.generic_returns))
        })
}

/// Guava's `UPPER_UNDERSCORE.to(UPPER_CAMEL, name)`: each `_`-separated word with its first letter upper case and
/// the rest lower case.
fn camel(name: &str) -> String {
    name.split('_')
        .map(|word| {
            let mut letters = word.chars();
            match letters.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + &letters.as_str().to_ascii_lowercase(),
                None => String::new(),
            }
        })
        .collect()
}

/// `SuggestedFixes.prettyType` with `qualifyType` in the scope of the compilation unit: from the class out, each
/// enclosing class is added until a name the file sees stands for it; a top-level class whose name the file sees
/// as another class keeps its package (otherwise Error Prone imports it).
pub(in crate::java::errorprone) fn pretty(context: &Context, kind: &Type) -> String {
    pretty_at(context, kind, context.file.tree.root_node())
}

/// `pretty` with the names that `scope` sees.
pub(in crate::java::errorprone) fn pretty_at(context: &Context, kind: &Type, scope: Node) -> String {
    match kind {
        Type::Class(name, arguments) => {
            let index = &context.resolver.index;
            let parts: Vec<&str> = name.split('.').collect();
            let top = (1..=parts.len())
                .find(|end| index.has(&parts[..*end].join(".")))
                .unwrap_or(parts.len());
            let mut shown = String::new();
            for end in (top..=parts.len()).rev() {
                shown = if shown.is_empty() {
                    parts[end - 1].to_string()
                } else {
                    format!("{}.{shown}", parts[end - 1])
                };
                let full = parts[..end].join(".");
                let found = context.resolver.class_name(scope, parts[end - 1]);
                if found.as_ref() == Some(&full) {
                    break;
                }
                if end == top && top > 1 && found.is_some() {
                    shown = format!("{}.{shown}", parts[..top - 1].join("."));
                }
            }
            if arguments.is_empty() {
                return shown;
            }
            let inner: Vec<String> = arguments
                .iter()
                .map(|argument| pretty_at(context, argument, scope))
                .collect();
            format!("{shown}<{}>", inner.join(", "))
        }
        Type::Array(element) => format!("{}[]", pretty_at(context, element, scope)),
        other => other.name(),
    }
}

/// A class declared in a block: Error Prone prints it by its simple name, which the engine's types do not tell.
pub(in crate::java::errorprone) fn local_classes(context: &Context) -> bool {
    let mut found = false;
    crate::engine::source::walk(context.file.tree.root_node(), |node| {
        let kinds = [
            "class_declaration",
            "record_declaration",
            "interface_declaration",
            "enum_declaration",
        ];
        if kinds.contains(&node.kind())
            && parent(node).is_some_and(|holder| {
                matches!(
                    holder.kind(),
                    "block" | "switch_block_statement_group" | "constructor_body"
                )
            })
        {
            found = true;
        }
    });
    found
}

/// Works out the types of a chain from its innermost receiver out, so that a long chain needs no deep recursion.
fn warm(resolver: &crate::java::types::scope::Resolver, node: Node) {
    let mut chain = vec![node];
    while let Some(Some(inner)) = chain.last().map(|last| receiver(*last).ok().flatten()) {
        chain.push(inner);
    }
    for link in chain.iter().rev() {
        let _ = resolver.type_of(*link);
    }
}

/// The chain's links have the types the engine reads for them when wildcards are kept, and none comes from a generic
/// method's inference.
fn plainly_typed(context: &Context, links: &[Node]) -> bool {
    let kept = context.resolver.wildcards();
    links.iter().all(|link| {
        let generic = link.kind() == "method_invocation"
            && link.child_by_field_name("type_arguments").is_none()
            && context
                .resolver
                .resolve_call(*link)
                .is_none_or(|call| !call.method.type_parameters.is_empty());
        let same = kept
            .type_of(*link)
            .is_some_and(|with| Some(&with) == context.resolver.type_of(*link).as_ref());
        let wild = link.kind() == "method_invocation"
            && context
                .resolver
                .resolve_call(*link)
                .is_none_or(|call| call.method.generic_returns.has_wildcard());
        let field = link.kind() == "field_access" || link.kind() == "identifier";
        let generic_field = field
            && matches!(context.resolver.type_of(*link), Some(Type::Class(_, ref arguments)) if !arguments.is_empty());
        same && !wild && !(field && *link != links[0]) && !generic_field && (!generic || *link == links[0])
    })
}

/// A field that is static, also by being declared in an interface.
fn static_field(context: &Context, declaration: Node) -> bool {
    if !matches!(declaration.kind(), "field_declaration" | "constant_declaration") {
        return false;
    }
    let modifiers = children(declaration)
        .into_iter()
        .find(|part| part.kind() == "modifiers");
    let written = modifiers.is_some_and(|list| children(list).iter().any(|part| context.text(*part) == "static"));
    written || parent(declaration).is_some_and(|body| matches!(body.kind(), "interface_body" | "annotation_type_body"))
}

/// The first `.` token of a node at or after an offset.
fn first_dot(node: Node, from: usize) -> Option<usize> {
    let mut found = None;
    crate::engine::source::walk(node, |part| {
        if found.is_none() && part.kind() == "." && part.child_count() == 0 && part.start_byte() >= from {
            found = Some(part.start_byte());
        }
    });
    found
}

/// The fix for the reported tree, the last place of `path` being the compilation unit and the first the reported tree.
pub fn fix(context: &Context, slots: &[Slot], path: Vec<usize>) -> Built {
    let chain = Chain { context, slots, path };
    match fixed(&chain) {
        Ok(Some(fix)) => Built::Fixed(fix),
        Ok(None) => Built::Plain,
        Err(()) => Built::Unknown,
    }
}

fn fixed(chain: &Chain) -> Result<Option<Fix>, ()> {
    let context = chain.context;
    if local_classes(context) {
        return Err(());
    }
    if let Some(leaf) = chain.path.iter().find_map(|at| chain.slots[*at].node) {
        warm(context.resolver, leaf);
    }
    let Some(outer) = outermost_builder(chain)? else {
        return Ok(None);
    };
    let Some(call) = chain.around(outer, 2)?.node.filter(|node| is_build(context, *node)) else {
        return Ok(None);
    };
    let enclosing = chain.around(outer, 3)?;
    let declarator = parent(call).filter(|holder| holder.kind() == "variable_declarator");
    let field = enclosing
        .node
        .filter(|node| enclosing.kind == "VARIABLE" && static_field(context, *node))
        .zip(declarator);
    if enclosing.kind != "RETURN" && field.is_none() {
        return Ok(None);
    }
    let statements = statements(chain, chain.slots[chain.path[outer]].node.ok_or(())?)?;
    match field {
        Some((declaration, declarator)) => factory(context, call, declaration, declarator, &statements).map(Some),
        None => {
            let statement = enclosing.node.ok_or(())?;
            let replacement = format!("{statements}return builder.build();");
            let fix = Fix::replace(statement.start_byte(), statement.end_byte(), replacement);
            Ok(Some(fix))
        }
    }
}

/// How far up the path the last of the first run of builder calls stands.
fn outermost_builder(chain: &Chain) -> Result<Option<usize>, ()> {
    let mut last = None;
    for at in 0..chain.path.len() {
        if chain.is_builder(at)? {
            last = Some(at);
        } else if last.is_some() {
            break;
        }
    }
    Ok(last)
}

/// Whether a node calls a method on an object whose name starts with `build`.
fn is_build(context: &Context, node: Node) -> bool {
    node.kind() == "method_invocation"
        && node.child_by_field_name("object").is_some()
        && node
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name).starts_with("build"))
}

/// The calls that return the builder itself, from the one that makes it to `last`.
fn links<'t>(chain: &Chain<'_, 't>, last: Node<'t>, builder: &Type) -> Result<Vec<Node<'t>>, ()> {
    let mut links = Vec::new();
    let mut current = Some(last);
    while let Some(node) = current {
        let kind = chain.type_of(node).ok_or(())?;
        if kind.name() != builder.name() || !matches!(kind, Type::Class(..)) {
            break;
        }
        links.push(node);
        if node.kind() == "object_creation_expression" {
            break;
        }
        current = receiver(node)?;
    }
    links.reverse();
    Ok(links)
}

/// The chain up to `last` as one statement for each call, on a variable `builder`.
fn statements<'t>(chain: &Chain<'_, 't>, last: Node<'t>) -> Result<String, ()> {
    let context = chain.context;
    let builder = chain.type_of(last).ok_or(())?;
    let links = links(chain, last, &builder)?;
    let first = *links.first().ok_or(())?;
    let generic = matches!(&builder, Type::Class(_, arguments) if !arguments.is_empty());
    if !printable(&builder, last)
        || inferred(context, first)
        || !plainly_typed(context, &links)
        || (generic && !written_arguments(context, &links))
    {
        return Err(());
    }
    let text = &context.file.text;
    let mut statements = format!("{} builder = {};", pretty(context, &builder), context.text(first));
    for pair in links.windows(2) {
        let (start, end) = (pair[0].end_byte(), pair[1].end_byte());
        let dot = first_dot(pair[1], start).filter(|dot| *dot < end).ok_or(())?;
        let _ = write!(statements, "{}builder{};", &text[start..dot], &text[dot..end]);
    }
    Ok(statements)
}

/// A static field built by a method of its own that runs the statements.
fn factory(context: &Context, call: Node, declaration: Node, declarator: Node, statements: &str) -> Result<Fix, ()> {
    let name = declarator.child_by_field_name("name").ok_or(())?;
    let factory = format!("create{}", camel(context.text(name)));
    let written = declaration
        .child_by_field_name("type")
        .map_or("?", |written| context.text(written));
    let declared = context
        .resolver
        .declared_type(declaration, Some(declarator))
        .filter(|kind| printable(kind, declaration) && !written.contains('?'))
        .ok_or(())?;
    let shown = pretty(context, &declared);
    let added = format!("private static {shown} {factory}() {{ {statements} return builder.build(); }}");
    Ok(Fix::replace(call.start_byte(), call.end_byte(), format!("{factory}()"))
        .insert(variable_end(declaration, declarator), added))
}

/// Where javac ends a field's tree: after the `,` that follows it, or the `;` after the last declarator.
fn variable_end(declaration: Node, declarator: Node) -> usize {
    let after = children(declaration)
        .into_iter()
        .find(|part| part.start_byte() >= declarator.end_byte() && matches!(part.kind(), "," | ";"));
    after.map_or(declaration.end_byte(), |token| token.end_byte())
}
