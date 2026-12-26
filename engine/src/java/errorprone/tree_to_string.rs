//! TreeToString: `Tree#toString` used inside a `BugChecker`.
use super::Context;
use super::fixes::Fix;
use super::hierarchy::{closure, formals};
use super::owners::{is_descendant, receiver_name};
use super::parts::{arguments, preferred};
use super::shape::is_class;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::errorprone::parts::name_text;
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::model::{Type, flag};
use tree_sitter::Node;

const MESSAGE: &str = "Tree#toString shouldn't be used.";
const TREE: &str = "com.sun.source.tree.Tree";
const VISITOR_STATE: &str = "com.google.errorprone.VisitorState";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Implicit,
    Explicit,
    None,
}

fn is_tree(context: &Context, kind: &Type) -> bool {
    matches!(kind.erased(), Type::Class(name, _) if context.resolver.index.is_subtype(&name, TREE))
}

/// What decides whether a field in scope can be named from the place of the match.
struct FieldFacts {
    owner: String,
    is_static: bool,
    is_private: bool,
    reachable: bool,
    same_package: bool,
}

fn is_static_class(node: Node) -> bool {
    has_modifier(node, "static")
        || (is_class(node)
            && (node.kind() != "class_declaration" || in_interface_body(node))
            && parent(node).is_some_and(|up| up.kind() != "program"))
}

fn in_interface_body(node: Node) -> bool {
    parent(node).is_some_and(|up| matches!(up.kind(), "interface_body" | "annotation_type_body"))
}

/// JLS 8.3.1: the code at the node is in a static context.
fn in_static_context(node: Node) -> bool {
    let mut prev = node;
    let mut current = parent(node);
    while let Some(at) = current {
        match at.kind() {
            "method_declaration" => return has_modifier(at, "static"),
            "static_initializer" => return true,
            "field_declaration" => {
                return has_modifier(at, "static")
                    && declarators(at).into_iter().any(|declarator| {
                        declarator
                            .child_by_field_name("value")
                            .is_some_and(|value| value.id() == prev.id())
                    });
            }
            "explicit_constructor_invocation" => return true,
            _ => {}
        }
        prev = at;
        current = parent(at);
    }
    false
}

fn static_symbol(context: &Context, node: Node) -> bool {
    match node.kind() {
        "method_invocation" => context
            .resolver
            .resolve_call(node)
            .is_some_and(|resolved| resolved.method.is_static),
        "method_declaration" | "field_declaration" => has_modifier(node, "static"),
        kind if is_class(node) || kind == "object_creation_expression" => is_class(node) && is_static_class(node),
        _ => false,
    }
}

fn field_visible(context: &Context, node: Node, field: &FieldFacts) -> bool {
    if !field.is_static && (in_static_context(node) || is_behind_static(context, node, &field.owner)) {
        return false;
    }
    field.reachable || !field.is_private
}

/// Whether something static stands between the place and the class that owns the field. Unlike in
/// `idents`, a constant of an interface does not count as static here.
fn is_behind_static(context: &Context, node: Node, owner: &str) -> bool {
    let is_owner = |at: Node| {
        let name = context.resolver.scope.names.get(&at.id());
        is_class(at) && name.is_some_and(|name| *name == owner)
    };
    let mut around = std::iter::successors(parent(node), |at| parent(*at)).take_while(|at| !is_owner(*at));
    let barrier = around.find(|at| static_symbol(context, *at));
    barrier.is_some_and(|at| ancestors_have_owner(context, at, owner))
}

fn ancestors_have_owner(context: &Context, from: Node, owner: &str) -> bool {
    std::iter::successors(parent(from), |at| parent(*at)).any(|at| {
        is_class(at)
            && context
                .resolver
                .scope
                .names
                .get(&at.id())
                .is_some_and(|name| name == owner)
    })
}

fn is_final_local(context: &Context, declaration: Node, name: &str, scope: Node) -> bool {
    if has_modifier(declaration, "final") {
        return true;
    }
    let initialized = declaration.kind() == "formal_parameter" || declaration.child_by_field_name("value").is_some();
    let mut assigned = 0;
    walk(scope, |node| {
        let target = match node.kind() {
            "assignment_expression" => node.child_by_field_name("left"),
            "update_expression" => node.named_child(0),
            _ => None,
        };
        if target.is_some_and(|target| target.kind() == "identifier" && context.text(target) == name) {
            assigned += 1;
        }
    });
    assigned == 0 || (!initialized && assigned == 1)
}

fn captured(node: Node, scope: Node) -> bool {
    std::iter::successors(parent(node), |at| parent(*at))
        .take_while(|at| at.id() != scope.id())
        .any(|at| {
            at.kind() == "lambda_expression"
                || (at.kind() == "object_creation_expression"
                    && children(at).iter().any(|part| part.kind() == "class_body"))
                || (is_class(at) && parent(at).is_some_and(|up| up.kind() == "block"))
        })
}

type Found<'t> = Vec<(String, Option<(Node<'t>, Node<'t>)>, Option<FieldFacts>)>;

/// The variables of a `VisitorState` type in scope of a place, from the inside out.
struct States<'c, 'a, 't> {
    context: &'c Context<'a>,
    found: Found<'t>,
}

impl<'t> States<'_, '_, 't> {
    fn collect(&mut self, node: Node<'t>) {
        let mut prev = node;
        while let Some(at) = parent(prev) {
            let is_class = is_class(at)
                || at.kind() == "object_creation_expression"
                    && children(at).iter().any(|part| part.kind() == "class_body");
            if is_class {
                self.add_fields(at, prev);
            }
            for (declaration, declarator) in declared_in(at, prev) {
                self.add_local(declaration, declarator, at);
            }
            prev = at;
        }
    }

    fn wants(&self, kind: Option<Type>) -> bool {
        let index = self.context.resolver.index;
        let kind = kind.map(|kind| kind.erased());
        matches!(kind, Some(Type::Class(name, _)) if index.is_subtype(&name, VISITOR_STATE))
    }

    fn add_local(&mut self, declaration: Node<'t>, declarator: Option<Node<'t>>, scope: Node<'t>) {
        let is_wanted = self.wants(self.context.resolver.declared_type(declaration, declarator));
        let name = declarator.unwrap_or(declaration).child_by_field_name("name");
        if let Some(name) = name.filter(|_| is_wanted) {
            let name = self.context.text(name).to_string();
            self.found.push((name, Some((declaration, scope)), None));
        }
    }

    fn add_fields(&mut self, class: Node<'t>, prev: Node<'t>) {
        let context = self.context;
        let Some(owner) = context.resolver.scope.names.get(&class.id()) else {
            return;
        };
        let Some(body) = children(class).into_iter().find(|part| part.kind().ends_with("_body")) else {
            return;
        };
        let package = &context.resolver.scope.package;
        for member in children(body)
            .into_iter()
            .take_while(|member| member.id() != prev.id())
            .filter(|member| matches!(member.kind(), "field_declaration" | "constant_declaration"))
        {
            for declarator in declarators(member) {
                let is_wanted = self.wants(context.resolver.declared_type(member, Some(declarator)));
                let Some(name) = declarator.child_by_field_name("name").filter(|_| is_wanted) else {
                    continue;
                };
                let is_static = has_modifier(member, "static")
                    || member.kind() == "constant_declaration"
                    || in_interface_body(member);
                let facts = FieldFacts {
                    owner: owner.clone(),
                    is_static,
                    is_private: has_modifier(member, "private"),
                    reachable: true,
                    same_package: true,
                };
                self.found.push((context.text(name).to_string(), None, Some(facts)));
            }
        }
        let index = context.resolver.index;
        for parent_class in closure(index, owner) {
            let Some(info) = index.get(&parent_class) else { continue };
            for field in &info.fields {
                if !self.wants(Some(field.generic.clone())) {
                    continue;
                }
                let flags = field.flags;
                let facts = FieldFacts {
                    owner: parent_class.clone(),
                    is_static: flags & flag::STATIC != 0,
                    is_private: field.is_private,
                    reachable: false,
                    same_package: info.package == *package,
                };
                let public_or_protected = flags & (flag::PUBLIC | flag::PROTECTED) != 0;
                if facts.same_package || public_or_protected {
                    self.found.push((field.name.clone(), None, Some(facts)));
                }
            }
        }
    }
}

/// The local variables and parameters the node declares for the part `prev` of it.
fn declared_in<'t>(at: Node<'t>, prev: Node<'t>) -> Vec<(Node<'t>, Option<Node<'t>>)> {
    let parameters = match at.kind() {
        "block" | "constructor_body" | "for_statement" => {
            let is_loop = at.kind() == "for_statement";
            let before = children(at)
                .into_iter()
                .take_while(|part| is_loop || part.id() != prev.id())
                .filter(|part| part.kind() == "local_variable_declaration");
            let declared = before.flat_map(|part| declarators(part).into_iter().map(move |each| (part, Some(each))));
            return declared.collect();
        }
        "method_declaration" | "constructor_declaration" => formals(at),
        "lambda_expression" => {
            let mut parameters = at.child_by_field_name("parameters").map_or_default(named_children);
            parameters.retain(|parameter| parameter.kind() == "formal_parameter");
            parameters
        }
        "catch_clause" => {
            let mut parts = children(at);
            parts.retain(|part| part.kind() == "catch_formal_parameter");
            parts
        }
        "enhanced_for_statement" => vec![at],
        _ => Vec::new(),
    };
    parameters.into_iter().map(|parameter| (parameter, None)).collect()
}

/// The first variable in scope of a `VisitorState` type, in the order of `FindIdentifiers.findAllIdents`.
fn visitor_state(context: &Context, node: Node) -> Option<String> {
    let mut states = States {
        context,
        found: Vec::new(),
    };
    states.collect(node);
    for (name, local, field) in states.found {
        let visible = match (&local, &field) {
            (Some((declaration, scope)), _) => {
                !captured(node, *scope) || is_final_local(context, *declaration, &name, *scope)
            }
            (None, Some(field)) => field_visible(context, node, field),
            _ => true,
        };
        if visible {
            return Some(name);
        }
    }
    None
}

fn replacement(context: &Context, state: &str, expression: Node) -> String {
    if expression.kind() == "method_invocation" && name_text(context, expression) == "Literal" {
        let treemaker = receiver_name(context, expression, false)
            .is_some_and(|owner| is_descendant(context, &owner, &["com.sun.tools.javac.tree.TreeMaker"]));
        if let (true, [only]) = (treemaker, arguments(expression).as_slice()) {
            return format!("{state}.getConstantExpression({})", context.text(*only));
        }
    }
    format!("{state}.getSourceForNode({})", context.text(expression))
}

fn implicit_fix(context: &Context, at: Node, expression: Node) -> Vec<Fix> {
    match visitor_state(context, at) {
        Some(state) => vec![Fix::replace(
            expression.start_byte(),
            expression.end_byte(),
            replacement(context, &state, expression),
        )],
        None => Vec::new(),
    }
}

fn explicit_fix(context: &Context, at: Node, call: Node, expression: Node) -> Vec<Fix> {
    let Some(receiver) = call.child_by_field_name("object") else {
        return Vec::new();
    };
    let from = if receiver.id() == expression.id() {
        at
    } else {
        expression
    };
    match visitor_state(context, from) {
        Some(state) => vec![Fix::replace(
            call.start_byte(),
            call.end_byte(),
            replacement(context, &state, receiver),
        )],
        None => Vec::new(),
    }
}

fn handle(context: &Context, visited: Node, kind: &Type, call: Node, expression: Node, how: Kind) {
    if !is_tree(context, kind) {
        return;
    }
    let fixes = match how {
        Kind::Implicit => implicit_fix(context, visited, expression),
        Kind::Explicit => explicit_fix(context, visited, call, expression),
        Kind::None => Vec::new(),
    };
    context.report_fixed("TreeToString", visited, preferred(expression), MESSAGE, &fixes);
}

fn handle_expression(context: &Context, visited: Node, expression: Node, how: Kind) {
    if let Some(kind) = context.resolver.type_of(expression) {
        handle(context, visited, &kind, expression, expression, how);
    }
}

/// Whether the argument is one of the elements given for a varargs parameter.
fn element_of_varargs(context: &Context, call: Node, argument: Node, formal: &[Type], varargs: bool) -> bool {
    if !varargs {
        return false;
    }
    let args = arguments(call);
    let Some(index) = args.iter().position(|each| each.id() == argument.id()) else {
        return false;
    };
    if index + 1 < formal.len() {
        return false;
    }
    if args.len() > formal.len() {
        return true;
    }
    match context.resolver.type_of(argument) {
        Some(kind @ Type::Array(_)) => formal
            .last()
            .is_none_or(|last| kind.erased() != last.erased() && !is_array_subtype(context, &kind, last)),
        _ => true,
    }
}

fn is_array_subtype(context: &Context, kind: &Type, of: &Type) -> bool {
    match (kind, of) {
        (Type::Array(a), Type::Array(b)) => match (&**a, &**b) {
            (Type::Class(x, _), Type::Class(y, _)) => context.resolver.index.is_subtype(x, y),
            (x, y) => x == y,
        },
        _ => false,
    }
}

fn method_call(context: &Context, node: Node) {
    let Some(resolved) = context.resolver.resolve_call(node) else {
        return;
    };
    let name = name_text(context, node);
    let method = &resolved.method;
    let owner = if node.child_by_field_name("object").is_some() {
        resolved.receiver.erased().name()
    } else {
        resolved.declaring.clone()
    };
    let object = Type::class("java.lang.Object");
    let args = arguments(node);
    let one_object = method.parameters == [object];
    let is_static = method.is_static;
    let owned_by = |class: &str| is_descendant(context, &owner, &[class]);
    let prints = match name {
        "print" | "println" => one_object && owned_by("java.io.PrintStream"),
        "append" => one_object && owner == "java.lang.StringBuilder",
        "log" => owned_by("com.google.common.flogger.LoggingApi"),
        _ => false,
    };
    if !is_static && prints {
        for argument in &args {
            handle_expression(context, node, *argument, Kind::Implicit);
        }
    }
    let shown = match name {
        "valueOf" if is_static && owner == "java.lang.String" && one_object => args.first().copied(),
        "toString" if !is_static && method.parameters.is_empty() => node.child_by_field_name("object"),
        _ => None,
    };
    if let Some(shown) = shown
        && let Some(kind) = context.resolver.type_of(shown)
    {
        handle(context, node, &kind, node, shown, Kind::Explicit);
    }
    let formal = &method.parameters;
    let is_marked = |each: &String| each == "com.google.errorprone.annotations.FormatMethod";
    let is_format = method.detail.annotations.iter().any(is_marked)
        || owner == "java.lang.String" && name == if is_static { "format" } else { "formatted" };
    if is_format {
        for argument in &args {
            if element_of_varargs(context, node, *argument, formal, method.varargs) {
                handle_expression(context, node, *argument, Kind::Implicit);
            }
        }
    }
    if !is_static && name == "join" && owned_by("com.google.common.base.Joiner") {
        joiner(context, node, &args, formal, method.varargs);
    }
}

fn joiner(context: &Context, node: Node, args: &[Node], formal: &[Type], varargs: bool) {
    if varargs {
        for argument in args {
            let kind = context.resolver.type_of(*argument);
            let last_array = args.len() == formal.len() && args.last().is_some_and(|last| last.id() == argument.id());
            match kind {
                Some(Type::Array(component)) if last_array => {
                    handle(context, node, &component, *argument, *argument, Kind::Implicit);
                }
                Some(kind) => handle(context, node, &kind, *argument, *argument, Kind::Implicit),
                None => {}
            }
        }
    } else if formal == [Type::class("java.lang.Iterable")] {
        let Some(argument) = args.first() else { return };
        let Some(kind) = context.resolver.type_of(*argument) else {
            return;
        };
        let given = context
            .resolver
            .index
            .arguments_as(&kind, "java.lang.Iterable")
            .unwrap_or_default();
        if let Some(element) = given.first() {
            handle(context, node, element, *argument, *argument, Kind::None);
        }
    }
}

fn member_reference(context: &Context, node: Node) {
    let Some(target) = context.resolver.type_of(node) else {
        return;
    };
    let Some((parameters, _)) = context.resolver.function_type(&target) else {
        return;
    };
    let Some(first) = parameters.first() else { return };
    let Some((_, class, method, _)) = context.resolver.reference_method(node, std::slice::from_ref(first)) else {
        return;
    };
    let to_string = method.name == "toString" && method.parameters.is_empty();
    let value_of = method.name == "valueOf"
        && method.is_static
        && class.name == "java.lang.String"
        && method.parameters == [Type::class("java.lang.Object")];
    if (to_string || value_of) && is_tree(context, first) {
        context.report_fixed("TreeToString", node, node.start_byte(), MESSAGE, &[]);
    }
}

fn check(context: &Context, node: Node) {
    let field = |name: &str| node.child_by_field_name(name);
    let is_operator = |sign: &str| field("operator").is_some_and(|operator| operator.kind() == sign);
    let is_string = |value: Node| {
        let kind = context.resolver.type_of(value);
        matches!(kind, Some(Type::Class(name, _)) if name == "java.lang.String")
    };
    match node.kind() {
        "method_invocation" => method_call(context, node),
        "method_reference" => member_reference(context, node),
        "binary_expression" if is_operator("+") && is_string(node) => {
            for operand in ["left", "right"].into_iter().filter_map(field) {
                handle_expression(context, node, operand, Kind::Implicit);
            }
        }
        "assignment_expression" if is_operator("+=") && field("left").is_some_and(is_string) => {
            if let Some(value) = field("right") {
                handle_expression(context, node, value, Kind::Implicit);
            }
        }
        _ => {}
    }
}

pub fn tree_to_string(context: &Context, root: Node) {
    let index = context.resolver.index;
    if !index.has("com.google.errorprone.bugpatterns.BugChecker") {
        return;
    }
    let mut checkers: Vec<Node> = Vec::new();
    walk(root, |node| {
        if is_class(node)
            && context
                .resolver
                .scope
                .names
                .get(&node.id())
                .is_some_and(|name| index.is_subtype(name, "com.google.errorprone.bugpatterns.BugChecker"))
        {
            checkers.push(node);
        }
    });
    for class in &checkers {
        if checkers.iter().any(|outer| {
            outer.id() != class.id() && outer.start_byte() <= class.start_byte() && class.end_byte() <= outer.end_byte()
        }) {
            continue;
        }
        walk(*class, |node| {
            if node.is_named() {
                check(context, node);
            }
        });
    }
}
