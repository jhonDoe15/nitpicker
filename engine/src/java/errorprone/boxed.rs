//! UnnecessaryBoxedVariable: a variable of a wrapper type that is only ever used as its primitive.
use super::Context;
use super::boxed_fixes::{
    Edit, assignment_edits, cast_call_edit, null_check_edit, primitive_name, simple_call_edit, variable_fix,
};
use super::fixes::Fix;
use super::hierarchy::{formals, has_annotation};
use super::keep::{VARIABLES, should_keep};
use super::vars::{Named, named};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::model::Type;
use std::collections::HashSet;
use tree_sitter::Node;

const NAME: &str = "UnnecessaryBoxedVariable";
const SUMMARY: &str = "It is unnecessary for this variable to be boxed. Use the primitive instead.";
const NULLABLE_FIELD: &str = "This field is assigned a primitive value, and not used in a boxed context. Prefer using the primitive type directly.";
const NULLABLE: &str = "All usages of this @Nullable variable would result in a NullPointerException when it actually is null. Use the primitive type if this variable should never be null, or else fix the code to avoid unboxing or invoking its instance methods.";
const WRAPPERS: [&str; 8] = [
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Double",
    "java.lang.Float",
    "java.lang.Boolean",
];
const CASTS: [&str; 7] = [
    "byteValue",
    "shortValue",
    "intValue",
    "longValue",
    "floatValue",
    "doubleValue",
    "booleanValue",
];
const TYPES: [&str; 5] = [
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];

fn wrapper(kind: Option<&Type>) -> bool {
    matches!(kind, Some(Type::Class(name, _)) if WRAPPERS.contains(&name.as_str()))
}

fn primitive(kind: Option<&Type>) -> bool {
    matches!(kind, Some(Type::Primitive(name)) if *name != "void")
}

fn numeric(kind: Option<&Type>) -> bool {
    matches!(kind, Some(Type::Primitive(name)) if !matches!(*name, "void" | "boolean"))
}

/// Whether an identifier stands where an expression can stand.
fn is_value(node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    let field = |name: &str| {
        holder
            .child_by_field_name(name)
            .is_some_and(|part| part.id() == node.id())
    };
    match holder.kind() {
        "method_invocation" | "field_access" => field("object"),
        "variable_declarator" | "cast_expression" | "enhanced_for_statement" | "element_value_pair" => field("value"),
        "lambda_expression" => field("body"),
        "instanceof_expression" => field("left"),
        "resource" => field("value") || holder.child_by_field_name("name").is_none(),
        "argument_list"
        | "parenthesized_expression"
        | "binary_expression"
        | "unary_expression"
        | "update_expression"
        | "ternary_expression"
        | "return_statement"
        | "expression_statement"
        | "array_access"
        | "array_initializer"
        | "assignment_expression"
        | "throw_statement"
        | "yield_statement"
        | "for_statement"
        | "assert_statement"
        | "dimensions_expr"
        | "switch_rule"
        | "element_value_array_initializer" => true,
        _ => false,
    }
}

/// `Integer.valueOf(...)` and its like.
fn is_value_of(context: &Context, expression: Node) -> bool {
    expression.kind() == "method_invocation"
        && expression
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "valueOf")
        && context.resolver.resolve_call(expression).is_some_and(|call| {
            let owner = if expression.child_by_field_name("object").is_some() {
                call.receiver.erased().name()
            } else {
                call.declaring.clone()
            };
            call.method.is_static && WRAPPERS.contains(&owner.as_str())
        })
}

/// A use of a variable that changes when the variable becomes a primitive.
#[derive(Clone, Copy)]
enum Pending<'t> {
    Assignment(Node<'t>),
    NullCheck(Node<'t>),
    Call(Node<'t>, Node<'t>, bool),
}

struct Usages<'c, 'a, 't> {
    context: &'c Context<'a>,
    boxed: HashSet<usize>,
    dereferenced: HashSet<usize>,
    /// The body of each class of the file by its simple name.
    bodies: std::collections::HashMap<String, Node<'t>>,
    /// By declaration without a written type: whether its first use had a wrapper type.
    inferred: std::cell::RefCell<std::collections::HashMap<usize, bool>>,
    /// By declaration: the uses that need an edit when it becomes a primitive, worked out only for a reported variable.
    edits: std::collections::HashMap<usize, Vec<Pending<'t>>>,
}

/// The type of an expression; a conditional with a primitive branch and a primitive or wrapper branch is primitive.
fn kind_of(context: &Context, expression: Node) -> Option<Type> {
    let expression = crate::java::types::expr::unwrap(expression);
    if expression.kind() == "ternary_expression" {
        let first = expression
            .child_by_field_name("consequence")
            .and_then(|branch| kind_of(context, branch));
        let second = expression
            .child_by_field_name("alternative")
            .and_then(|branch| kind_of(context, branch));
        if (primitive(first.as_ref()) && (primitive(second.as_ref()) || wrapper(second.as_ref())))
            || (primitive(second.as_ref()) && wrapper(first.as_ref()))
        {
            return first.map(Type::unboxed_or_same);
        }
    }
    context.resolver.type_of(expression)
}

fn field_of<'t>(usages: &Usages<'_, 't, 't>, access: Node<'t>) -> Option<Node<'t>> {
    let context = usages.context;
    let object = access.child_by_field_name("object")?;
    let name = context.text(access.child_by_field_name("field")?);
    let body = match object.kind() {
        "this" => std::iter::successors(parent(access), |at| parent(*at))
            .find(|at| at.kind().ends_with("_body") && at.kind() != "constructor_body")?,
        "identifier" => usages
            .bodies
            .get(context.text(object))
            .copied()
            .filter(|_| named(context, object).is_none())?,
        _ => return None,
    };
    let mut members = children(body);
    if let Some(inner) = members
        .iter()
        .find(|part| part.kind() == "enum_body_declarations")
        .copied()
    {
        members = children(inner);
    }
    match members
        .iter()
        .find(|part| matches!(part.kind(), "field_declaration" | "constant_declaration"))
        .and_then(|first| parent(*first))
    {
        Some(holder) => context.scopes.field(holder, name),
        None => None,
    }
}

impl<'t> Usages<'_, '_, 't> {
    /// The declaration behind a name or field access, when it holds a wrapper.
    fn symbol(&self, node: Node<'t>) -> Option<usize> {
        let found = match node.kind() {
            "identifier" if is_value(node) => match named(self.context, node)? {
                Named::Variable(found) | Named::Other(found) => found,
            },
            "field_access" => field_of(self, node)?,
            _ => return None,
        };
        self.holds_wrapper(found, node).then_some(found.id())
    }

    /// Whether a declaration is written with a wrapper type; the type of the usage decides where none is written.
    fn holds_wrapper(&self, found: Node, usage: Node) -> bool {
        let holder = match found.kind() {
            "variable_declarator" => parent(found),
            "resource" | "formal_parameter" | "enhanced_for_statement" => Some(found),
            "catch_formal_parameter" | "spread_parameter" | "enum_constant" => return false,
            _ => None,
        };
        let written = holder
            .and_then(|holder| holder.child_by_field_name("type"))
            .map(|kind| self.context.text(kind));
        match written {
            Some("var") | None => *self
                .inferred
                .borrow_mut()
                .entry(found.id())
                .or_insert_with(|| wrapper(self.context.resolver.type_of(usage).as_ref())),
            Some(written) => {
                let simple = written.strip_prefix("java.lang.").unwrap_or(written);
                found.child_by_field_name("dimensions").is_none()
                    && WRAPPERS.iter().any(|name| name.rsplit('.').next() == Some(simple))
            }
        }
    }

    fn edits_of(&self, symbol: usize) -> Vec<Edit> {
        let pending = self.edits.get(&symbol).map_or_default(Vec::as_slice);
        pending
            .iter()
            .flat_map(|use_of| match *use_of {
                Pending::Assignment(right) => assignment_edits(self.context, right, is_value_of(self.context, right)),
                Pending::NullCheck(call) => null_check_edit(self.context, call).into_iter().collect(),
                Pending::Call(call, receiver, true) => {
                    cast_call_edit(self.context, call, receiver).into_iter().collect()
                }
                Pending::Call(call, receiver, false) => {
                    simple_call_edit(self.context, call, receiver).into_iter().collect()
                }
            })
            .collect()
    }

    fn value_of(&self, expression: Node) -> bool {
        is_value_of(self.context, expression)
    }

    /// Whether the place of the expression takes a primitive; `None` when the place takes no value at all.
    fn wants_primitive(&self, expression: Node) -> Option<bool> {
        let resolver = self.context.resolver;
        let mut inner = expression;
        let mut holder = parent(expression)?;
        while holder.kind() == "parenthesized_expression" {
            inner = holder;
            holder = parent(holder)?;
        }
        let field = |name: &str| {
            holder
                .child_by_field_name(name)
                .is_some_and(|part| part.id() == inner.id())
        };
        let typed = |node: Option<Node>| node.and_then(|node| kind_of(self.context, node));
        let expected = || Some(primitive(resolver.expected(expression).as_ref()));
        match holder.kind() {
            "array_access" => Some(field("index")),
            "assert_statement" => Some(holder.named_child(0).is_some_and(|first| first.id() == inner.id())),
            "assignment_expression" => Some(self.assigns_primitive(holder)),
            "enhanced_for_statement" => field("value").then_some(false),
            "instanceof_expression"
            | "synchronized_statement"
            | "throw_statement"
            | "update_expression"
            | "field_access" => Some(false),
            "cast_expression" => Some(primitive(
                holder
                    .child_by_field_name("type")
                    .and_then(|kind| resolver.type_node(kind))
                    .as_ref(),
            )),
            "variable_declarator" => {
                let declaration = parent(holder)?;
                let written = declaration.child_by_field_name("type")?;
                let kind = if self.context.text(written) == "var" {
                    typed(Some(inner))
                } else {
                    resolver.declared_type(declaration, Some(holder))
                };
                Some(primitive(kind.as_ref()))
            }
            "binary_expression" => self.operates_on_primitives(holder),
            "ternary_expression" => Some(field("condition") || primitive(typed(Some(holder)).as_ref())),
            "unary_expression" | "if_statement" | "while_statement" | "do_statement" | "switch_expression"
            | "dimensions_expr" => Some(true),
            "for_statement" => field("condition").then_some(true),
            "lambda_expression" => field("body").then(expected).flatten(),
            "argument_list" | "return_statement" | "array_initializer" => expected(),
            "yield_statement" => {
                let switch =
                    std::iter::successors(parent(holder), |at| parent(*at)).find(|at| at.kind() == "switch_expression");
                Some(primitive(typed(switch).as_ref()))
            }
            _ => None,
        }
    }

    /// Whether an assignment unboxes the value on its right.
    fn assigns_primitive(&self, assignment: Node) -> bool {
        let part = |name: &str| assignment.child_by_field_name(name);
        let left = || part("left").and_then(|left| kind_of(self.context, left));
        match part("operator").map(|operator| self.context.text(operator)) {
            Some("=") => primitive(left().as_ref()),
            Some("+=") => !matches!(
                left(),
                Some(Type::Class(name, _)) if self.context.resolver.index.is_subtype("java.lang.String", &name)
            ),
            _ => true,
        }
    }

    /// Whether a binary operator unboxes its operands.
    fn operates_on_primitives(&self, operation: Node) -> Option<bool> {
        let operator = self.context.text(operation.child_by_field_name("operator")?);
        if !matches!(operator, "+" | "==" | "!=") {
            return Some(true);
        }
        let [left, right] = ["left", "right"].map(|side| {
            let operand = operation.child_by_field_name(side);
            operand.and_then(|operand| kind_of(self.context, operand))
        });
        if operator == "+" {
            let is_string = |kind: &Option<Type>| kind.as_ref().is_some_and(|kind| kind.name() == "java.lang.String");
            return Some(!is_string(&left) && !is_string(&right));
        }
        let boolean = |kind: Option<&Type>| matches!(kind, Some(Type::Primitive("boolean")));
        // Two values of wrapper types are compared as objects.
        let compares = |is_kind: &dyn Fn(Option<&Type>) -> bool| {
            let unboxed = |kind: &Option<Type>| is_kind(kind.clone().map(Type::unboxed_or_same).as_ref());
            match (is_kind(left.as_ref()), is_kind(right.as_ref())) {
                (true, true) => true,
                (false, false) => false,
                _ => unboxed(&left) || unboxed(&right),
            }
        };
        Some(compares(&numeric) || compares(&boolean))
    }

    fn identifier(&mut self, node: Node<'t>) {
        let Some(symbol) = self.symbol(node) else { return };
        self.dereferenced.insert(symbol);
        if self.wants_primitive(node) == Some(false) {
            self.boxed.insert(symbol);
        }
    }

    fn null_check(&self, call: Node) -> bool {
        let name = call
            .child_by_field_name("name")
            .map_or_default(|name| self.context.text(name));
        let owner = match name {
            "checkNotNull" => "com.google.common.base.Preconditions",
            "verifyNonNull" => "com.google.common.base.Verify",
            "requireNonNull" => "java.util.Objects",
            _ => return false,
        };
        self.context
            .resolver
            .resolve_call(call)
            .is_some_and(|resolved| resolved.method.is_static && resolved.declaring == owner)
    }

    fn call(&mut self, node: Node<'t>) -> bool {
        if self.null_check(node) {
            let first = node
                .child_by_field_name("arguments")
                .map_or_default(named_children)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"));
            if let Some(symbol) = first
                .map(crate::java::types::expr::unwrap)
                .and_then(|first| self.symbol_of_argument(first))
            {
                self.dereferenced.insert(symbol);
                self.edits.entry(symbol).or_default().push(Pending::NullCheck(node));
                return true;
            }
        }
        let Some(symbol) = node
            .child_by_field_name("object")
            .and_then(|receiver| self.symbol(receiver))
        else {
            return false;
        };
        let name = node
            .child_by_field_name("name")
            .map_or_default(|name| self.context.text(name));
        let fixable = matches!(name, "hashCode" | "toString") || CASTS.contains(&name);
        let instance = fixable
            && self
                .context
                .resolver
                .resolve_call(node)
                .is_some_and(|resolved| !resolved.method.is_static);
        if !instance {
            self.boxed.insert(symbol);
        } else if let Some(receiver) = node.child_by_field_name("object") {
            self.edits
                .entry(symbol)
                .or_default()
                .push(Pending::Call(node, receiver, CASTS.contains(&name)));
        }
        true
    }

    fn symbol_of_argument(&self, argument: Node<'t>) -> Option<usize> {
        match argument.kind() {
            "identifier" => match named(self.context, argument)? {
                Named::Variable(found) | Named::Other(found) => {
                    self.holds_wrapper(found, argument).then_some(found.id())
                }
            },
            _ => self.symbol(argument),
        }
    }

    fn scan(&mut self, node: Node<'t>) {
        match node.tag() {
            "assignment_expression" => {
                if self.is_scanned_assignment(node) {
                    return;
                }
            }
            "identifier" => return self.identifier(node),
            "field_access" => {
                if self.symbol(node).is_some_and(|symbol| self.boxed.contains(&symbol)) {
                    return;
                }
                self.identifier(node);
            }
            "variable_declarator" => {
                if self.boxed.contains(&node.id()) {
                    return;
                }
            }
            "method_invocation" => {
                if self.call(node) {
                    return;
                }
            }
            "method_reference" => {
                let symbol = children(node)
                    .first()
                    .filter(|first| first.kind() == "identifier")
                    .and_then(|first| self.symbol_of_argument(*first));
                if let Some(symbol) = symbol {
                    self.boxed.insert(symbol);
                    self.dereferenced.insert(symbol);
                    return;
                }
            }
            _ => {}
        }
        for child in children(node) {
            self.scan(child);
        }
    }

    /// Scans the value of an assignment, and says whether nothing is left to scan in it.
    fn is_scanned_assignment(&mut self, node: Node<'t>) -> bool {
        let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else {
            return true;
        };
        let operator = node.child_by_field_name("operator");
        if operator.is_none_or(|operator| self.context.text(operator) != "=") {
            self.scan(right);
            return true;
        }
        let kind = kind_of(self.context, right);
        let made = self.value_of(right) || right.kind() == "object_creation_expression";
        let plain = primitive(kind.as_ref()) || (kind.is_some() && made);
        if let Some(symbol) = self.symbol(left) {
            self.edits.entry(symbol).or_default().push(Pending::Assignment(right));
            if plain {
                self.scan(right);
            } else {
                self.boxed.insert(symbol);
            }
            return true;
        }
        // Error Prone skips the boxed value written into any variable of a wrapper type, a field of another
        // object or a parameter too: `bin.height = height` is no use that needs `height` boxed. An array
        // element has no variable symbol, so `slots[0] = height` still scans the value as a use.
        let variable = matches!(left.kind(), "identifier" | "field_access");
        !plain && variable && wrapper(kind_of(self.context, left).as_ref())
    }
}

/// Written `private`, or the constructor of an enum, which is private without saying so.
pub fn is_private(declaration: Node) -> bool {
    let owner = std::iter::successors(parent(declaration), |at| parent(*at)).find(|at| TYPES.contains(&at.kind()));
    let enumerated = declaration.kind() == "constructor_declaration"
        && owner.is_some_and(|owner| owner.kind() == "enum_declaration");
    has_modifier(declaration, "private") || enumerated
}

pub fn effectively_private(declaration: Node) -> bool {
    if is_private(declaration) {
        return true;
    }
    let mut current = Some(declaration);
    while let Some(at) = current {
        match at.kind() {
            kind if TYPES.contains(&kind) => {
                let local = parent(at).is_some_and(|holder| {
                    matches!(
                        holder.kind(),
                        "block" | "constructor_body" | "switch_block_statement_group"
                    )
                });
                if has_modifier(at, "private") || local {
                    return true;
                }
            }
            "object_creation_expression" | "enum_constant" => return true,
            _ => {}
        }
        current = parent(at);
    }
    false
}

fn can_change_signature(context: &Context, method: Node) -> bool {
    if super::throws::can_be_overridden(method) {
        return false;
    }
    if parent(method)
        .and_then(parent)
        .is_some_and(|owner| owner.kind() == "record_declaration")
        && method.kind() != "method_declaration"
    {
        let components = parent(method)
            .and_then(parent)
            .and_then(|owner| owner.child_by_field_name("parameters"))
            .map_or_default(named_children);
        let types = |list: Vec<Node>| {
            list.iter()
                .map(|part| {
                    part.child_by_field_name("type")
                        .map(|kind| context.text(kind).to_string())
                })
                .collect::<Vec<_>>()
        };
        if method.kind() == "compact_constructor_declaration"
            || types(formals(method))
                == types(
                    components
                        .into_iter()
                        .filter(|part| part.kind() == "formal_parameter")
                        .collect(),
                )
        {
            return false;
        }
    }
    !super::hierarchy::overrides(context, method)
}

impl Usages<'_, '_, '_> {
    /// The fix that gives a variable the primitive type of `kind`.
    fn unboxed(&self, declaration: Node, symbol: usize, value: Option<Node>, kind: Option<Type>) -> Fix {
        let is_wrapped = value.is_some_and(|value| is_value_of(self.context, value));
        let name = primitive_name(kind).unwrap_or_default();
        variable_fix(
            self.context,
            declaration,
            name,
            value,
            is_wrapped,
            &self.edits_of(symbol),
        )
    }

    fn check_declared(&self, node: Node, declarator: Node) {
        let context = self.context;
        let is_field = node.kind() != "local_variable_declaration";
        let declared = declared(context, node, Some(declarator));
        if !wrapper(declared.as_ref()) || self.boxed.contains(&declarator.id()) {
            return;
        }
        let value = declarator.child_by_field_name("value");
        let kind = value.and_then(|value| kind_of(context, value));
        let fits = if is_field {
            let fixed =
                node.kind() == "constant_declaration" || (has_modifier(node, "static") && has_modifier(node, "final"));
            fixed && effectively_private(node) && primitive(kind.as_ref()) && !should_keep(context, node, VARIABLES)
        } else {
            value.is_none_or(|value| primitive(kind.as_ref()) || (kind.is_some() && self.value_of(value)))
        };
        if fits {
            let fix = self.unboxed(node, declarator.id(), value, declared);
            report(context, node, declarator.child_by_field_name("name"), is_field, fix);
        }
    }

    fn check_loop(&self, node: Node) {
        let over = node
            .child_by_field_name("value")
            .and_then(|value| self.context.resolver.type_of(value));
        let fits = matches!(&over, Some(Type::Array(element)) if matches!(**element, Type::Primitive(_)));
        let declared = declared(self.context, node, None).filter(|kind| fits && wrapper(Some(kind)));
        if declared.is_some() && !self.boxed.contains(&node.id()) {
            let fix = self.unboxed(node, node.id(), None, declared);
            report(self.context, node, node.child_by_field_name("name"), false, fix);
        }
    }

    fn check_parameter(&self, node: Node) {
        let Some(method) = parent(node).and_then(parent) else {
            return;
        };
        let kind = self.context.resolver.declared_type(node, None);
        if matches!(method.kind(), "method_declaration" | "constructor_declaration")
            && wrapper(kind.as_ref())
            && self.dereferenced.contains(&node.id())
            && !self.boxed.contains(&node.id())
            && can_change_signature(self.context, method)
        {
            let fix = self.unboxed(node, node.id(), None, kind);
            report(self.context, node, node.child_by_field_name("name"), false, fix);
        }
    }
}

fn report(context: &Context, declaration: Node, name: Option<Node>, field: bool, fix: Fix) {
    let Some(name) = name else { return };
    let message = match (has_annotation(context, declaration, "Nullable"), field) {
        (false, _) => SUMMARY,
        (true, true) => NULLABLE_FIELD,
        (true, false) => NULLABLE,
    };
    context.report_fixed(NAME, name, name.start_byte(), message, &[fix]);
}

fn declared(context: &Context, declaration: Node, declarator: Option<Node>) -> Option<Type> {
    let written = declaration.child_by_field_name("type")?;
    if context.text(written) == "var" {
        return declarator
            .unwrap_or(declaration)
            .child_by_field_name("value")
            .and_then(|value| context.resolver.type_of(value));
    }
    context.resolver.declared_type(declaration, declarator)
}

pub fn unnecessary_boxed_variable(context: &Context, root: Node) {
    let is_written = |name: &&str| context.file.text.contains(name.rsplit('.').next().unwrap_or(name));
    if root.kind() != "program" || !WRAPPERS.iter().any(is_written) {
        return;
    }
    let mut bodies = std::collections::HashMap::new();
    walk(root, |part| {
        if TYPES.contains(&part.tag())
            && let (Some(name), Some(body)) = (part.child_by_field_name("name"), part.child_by_field_name("body"))
        {
            bodies.entry(context.text(name).to_string()).or_insert(body);
        }
    });
    let mut usages = Usages {
        context,
        boxed: HashSet::new(),
        dereferenced: HashSet::new(),
        bodies,
        inferred: std::cell::RefCell::default(),
        edits: std::collections::HashMap::default(),
    };
    usages.scan(root);
    walk(root, |node| match node.tag() {
        "local_variable_declaration" | "field_declaration" | "constant_declaration" => {
            for declarator in declarators(node) {
                usages.check_declared(node, declarator);
            }
        }
        "enhanced_for_statement" => usages.check_loop(node),
        "formal_parameter" => usages.check_parameter(node),
        _ => {}
    });
}
