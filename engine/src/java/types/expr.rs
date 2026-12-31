//! Static types of expressions, as far as declarations, the index and erased signatures give them.
use super::constant::{Constant, cast, char_value, literal, unary};
use super::model::{ClassInfo, Field, Method, MethodParts, OBJECT, Type};
use super::scope::{Resolver, enclosing_type, enclosing_types};
use crate::engine::source::{children, named_children};
use crate::java::fields::Fields;
use crate::java::types::model::{Bindings, mentions};
use tree_sitter::Node;
mod bodies;
mod bounds;
mod calls;
mod declared;
mod infer;
mod literals;
mod names;
pub(crate) mod patterns;
mod refusals;
mod rejected;
mod select;
mod typed;
pub use infer::solve::Solved;
pub use literals::string_value;
pub use refusals::{Guard, Kept};

const STRING: &str = "java.lang.String";

pub fn unwrap(node: Node) -> Node {
    crate::engine::source::unparenthesized(node)
}

fn boxed(name: &str) -> Option<&'static str> {
    Some(match name {
        "java.lang.Integer" => "int",
        "java.lang.Long" => "long",
        "java.lang.Short" => "short",
        "java.lang.Byte" => "byte",
        "java.lang.Character" => "char",
        "java.lang.Double" => "double",
        "java.lang.Float" => "float",
        "java.lang.Boolean" => "boolean",
        _ => return None,
    })
}

fn numeric_rank(kind: &Type) -> Option<u8> {
    let name = match kind {
        Type::Primitive(name) => *name,
        Type::Class(name, _) => boxed(name)?,
        _ => return None,
    };
    Some(match name {
        "byte" | "short" | "char" | "int" => 0,
        "long" => 1,
        "float" => 2,
        "double" => 3,
        _ => return None,
    })
}

/// The value of a string literal with its escapes decoded. Text blocks are left out.
pub fn literal_text(file: &crate::engine::source::SourceFile, literal: Node) -> Option<String> {
    let literal = unwrap(literal);
    if literal.kind() != "string_literal" {
        return None;
    }
    string_value(file.text_of(literal))
}

/// JLS 15.25: an `int` constant that the type `small` (`byte`, `short` or `char`) can hold.
fn fits(value: &Constant, small: &str) -> bool {
    let Constant::Int(value) = *value else { return false };
    match small {
        "byte" => i8::try_from(value).is_ok(),
        "short" => i16::try_from(value).is_ok(),
        "char" => u16::try_from(value).is_ok(),
        _ => false,
    }
}

pub fn widens(from: &str, to: &str) -> bool {
    const ORDER: &[&str] = &["byte", "short", "int", "long", "float", "double"];
    let place = |name: &str| ORDER.iter().position(|known| *known == name);
    match (if from == "char" { Some(1) } else { place(from) }, place(to)) {
        (Some(a), Some(b)) => a < b && !(from == "char" && to == "short"),
        _ => false,
    }
}

pub enum Binding<'a> {
    Local(Option<Type>),
    Field(Type, &'a ClassInfo, &'a Field),
}

pub enum Receiver {
    Value(Type),
    Static(String),
}

#[derive(Clone)]
enum Shape {
    Typed(Type),
    /// A lambda or method reference, with the parameter counts it can take (empty when not known),
    /// and whether it can stand for a function without a result, and for one with a result.
    /// The last flag: the body is known to give a primitive value, which PMD does not box in the first phase.
    /// Then the types the body is known to return, which the function's result has to take.
    Function(Vec<usize>, bool, bool, bool, Vec<Type>),
    /// A call of a generic method whose result is a type variable no parameter mentions (`any()`), with the
    /// variable's bound: its target decides the type, which is a reference type, so a primitive parameter takes it
    /// only once boxing is allowed.
    Free(Type),
    Unknown,
}

#[derive(Clone)]
pub struct Call {
    /// Called on a value of a raw type: member types are erased.
    pub raw: bool,
    pub receiver: Type,
    pub declaring: String,
    pub method: Method,
}

/// How many types one question may work out before it is given up: nested generic calls can ask for each other
/// over and over.
const WORK_LIMIT: u32 = 20_000;
/// Questions given up, over the whole run.
pub static GIVEN_UP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const FUNCTIONS: &[&str] = &["lambda_expression", "method_reference"];

/// Whether a lambda can stand for a function without a result, and for one with a result.
fn lambda_results(lambda: Node) -> (bool, bool) {
    let Some(body) = lambda.field("body") else {
        return (true, true);
    };
    if body.kind() != "block" {
        let statement = matches!(
            body.kind(),
            "method_invocation" | "assignment_expression" | "update_expression" | "object_creation_expression"
        );
        return (statement, true);
    }
    let returns = returns_of(body);
    let valued = returns.iter().any(|found| found.named_child_count() > 0);
    let bare = returns.iter().any(|found| found.named_child_count() == 0);
    let last = named_children(body)
        .into_iter()
        .rfind(|kid| !kid.kind().ends_with("comment"));
    let ends = last.is_some_and(|last| last.kind() == "throw_statement" || endless(last));
    (!valued, !bare && (valued || ends))
}

/// The `return` statements of a body, without those of a lambda or class inside it.
fn returns_of(body: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        for kid in children(node) {
            match kid.kind() {
                "lambda_expression" | "class_body" => {}
                "return_statement" => found.push(kid),
                _ => stack.push(kid),
            }
        }
    }
    found
}

/// Whether a loop cannot complete normally: its condition is missing or `true` and no `break` leaves it.
fn endless(statement: Node) -> bool {
    if !matches!(statement.kind(), "while_statement" | "for_statement" | "do_statement") {
        return false;
    }
    let forever = statement
        .field("condition")
        .is_none_or(|condition| unwrap(condition).kind() == "true");
    forever && !leaves(statement, false, false)
}

/// Whether a `break` inside `node` jumps out of the loop around it: one without a label outside any inner loop or
/// switch, or one with a label outside any labeled statement inside the loop.
fn leaves(node: Node, nested: bool, labeled: bool) -> bool {
    children(node).into_iter().any(|kid| match kid.kind() {
        "lambda_expression" | "class_body" => false,
        "break_statement" => {
            if kid.named_child(0).is_some() {
                !labeled
            } else {
                !nested
            }
        }
        "while_statement"
        | "for_statement"
        | "do_statement"
        | "enhanced_for_statement"
        | "switch_statement"
        | "switch_expression" => leaves(kid, true, labeled),
        "labeled_statement" => leaves(kid, nested, true),
        _ => leaves(kid, nested, labeled),
    })
}

/// The values a switch expression can have: what its arrow cases name and its `yield` statements give.
pub fn switch_values(expression: Node<'_>) -> Vec<Node<'_>> {
    let mut values = Vec::new();
    crate::engine::source::walk(expression, |node| {
        let owner = || {
            crate::engine::source::ancestor(node, &["switch_expression", "lambda_expression", "class_body"])
                .map(|owner| owner.id())
        };
        let value = match node.kind() {
            "switch_rule" => node
                .named_children(&mut node.walk())
                .last()
                .filter(|body| body.kind() == "expression_statement")
                .and_then(|body| body.named_child(0)),
            "yield_statement" => node.named_child(0),
            _ => None,
        };
        values.extend(value.filter(|_| owner() == Some(expression.id())));
    });
    values
}

pub fn call_arguments(call: Node<'_>) -> Vec<Node<'_>> {
    let Some(list) = call.field("arguments") else {
        return Vec::new();
    };
    let mut cursor = list.walk();
    list.named_children(&mut cursor)
        .filter(|node| !node.kind().ends_with("comment"))
        .collect()
}

impl<'a> Resolver<'a> {
    /// The class seen from inside itself: its type parameters stand for their bounds.
    fn own_type(&self, name: &str) -> Type {
        let own = |(variable, bound): &(String, Type)| {
            if self.symbolic {
                Type::Variable(variable.clone())
            } else {
                bound.clone()
            }
        };
        let bounds = self
            .index
            .get(name)
            .map(|info| info.type_parameters.iter().map(own).collect());
        Type::Class(name.to_string(), bounds.unwrap_or_default())
    }

    fn field_type(&self, owner: &Type, declaring: &ClassInfo, field: &Field) -> Type {
        if self.as_declared {
            return self.field_as_declared(owner, declaring, field);
        }
        let kind = field.generic.substitute(&self.member_map(owner, &declaring.name));
        if kind.open() && !self.symbolic {
            field.kind.clone()
        } else {
            kind
        }
    }

    pub fn raw(&self, kind: &Type) -> bool {
        matches!(kind, Type::Class(name, given) if given.is_empty() && self.index.generic(name))
    }

    fn field_of(&self, owner: &Type, name: &str) -> Option<Type> {
        let (declaring, field) = self.index.field(&owner.name(), name)?;
        if !self.as_declared
            && self.raw(owner)
            && declaring
                .type_parameters
                .iter()
                .any(|(name, _)| mentions(&field.generic, name))
        {
            return Some(field.kind.clone());
        }
        Some(self.field_type(owner, declaring, field))
    }

    /// The type a `var` that goes over the elements of a type gets.
    pub fn loop_element(&self, iterated: Type) -> Option<Type> {
        self.element_as_declared(&iterated).or_else(|| self.element(iterated))
    }

    fn element(&self, iterated: Type) -> Option<Type> {
        match iterated {
            Type::Array(element) => Some(*element),
            other => self
                .index
                .arguments_as(&other, "java.lang.Iterable")?
                .into_iter()
                .next()
                .filter(|kind| self.as_declared || !kind.open()),
        }
    }

    pub fn binding(&self, usage: Node, name: &str) -> Option<Binding<'a>> {
        self.binding_from(usage, name).map(|(binding, _)| binding)
    }

    /// Why an expression has no static type here; for measuring what the index cannot answer yet.
    pub fn untyped_cause(&self, expression: Node) -> &'static str {
        let expression = unwrap(expression);
        match expression.kind() {
            "identifier" => match self.binding(expression, self.file.text_of(expression)) {
                Some(Binding::Local(None)) => "inferred local or lambda parameter",
                Some(_) => "typed",
                None => "name not found",
            },
            "method_invocation" => match self.resolve_call(expression) {
                Some(_) => "call returning an uninferred type variable",
                None => match expression.field("object") {
                    Some(object) if self.receiver(object).is_none() => self.untyped_cause(object),
                    _ => "call not resolved",
                },
            },
            "field_access" => match expression.field("object") {
                Some(object) if self.receiver(object).is_none() => self.untyped_cause(object),
                _ => "field not found",
            },
            "array_access" => expression
                .field("array")
                .map_or("other", |array| self.untyped_cause(array)),
            "ternary_expression" | "switch_expression" => "conditional expression",
            _ => "other",
        }
    }

    pub fn is_variable(&self, usage: Node, name: &str) -> bool {
        self.binding(usage, name).is_some()
            || self.pattern_scopes(usage).iter().any(|listed| {
                listed
                    .iter()
                    .any(|(start, known, _)| self.pattern_visible(*start, usage) && known == name)
            })
    }

    /// Whether a pattern variable declared at `start` is seen at a usage. PMD does not see the variables of a case
    /// label's patterns inside that label's own `when` guard: there the name stays ambiguous and untyped.
    fn pattern_visible(&self, start: usize, usage: Node) -> bool {
        if start >= usage.start_byte() {
            return false;
        }
        let mut at = crate::engine::source::parent(usage);
        while let Some(node) = at {
            if node.kind() == "guard" {
                let label = crate::engine::source::parent(node);
                return self.in_guards
                    || !label.is_some_and(|label| label.start_byte() <= start && start < node.start_byte());
            }
            if matches!(
                node.kind(),
                "switch_rule" | "switch_block_statement_group" | "lambda_expression" | "class_body"
            ) {
                return true;
            }
            at = crate::engine::source::parent(node);
        }
        true
    }

    fn variable(&self, usage: Node, name: &str) -> Option<Type> {
        match self.binding(usage, name)? {
            Binding::Local(kind) => kind,
            Binding::Field(owner, declaring, field) => Some(self.field_type(&owner, declaring, field)),
        }
    }

    /// Whether a name or field access reads a compile-time constant field.
    pub fn constant_field(&self, expression: Node) -> bool {
        self.constant_field_as(expression, false)
    }

    /// `constant_field`, with `strict` asking for what the compiler itself takes for a constant.
    pub fn constant_field_as(&self, expression: Node, strict: bool) -> bool {
        let near = |class: &str| self.scope.names.values().any(|known| known == class);
        match expression.kind() {
            "identifier" => match self.binding(expression, self.file.text_of(expression)) {
                Some(Binding::Field(_, info, field)) => {
                    self.index.constant_field(&info.name, &field.name, &near, strict, 0)
                }
                _ => false,
            },
            "field_access" | "scoped_identifier" => {
                let (Some(object), Some(field)) = (
                    expression.field("object").or_else(|| expression.field("scope")),
                    expression.field("field").or_else(|| expression.field("name")),
                ) else {
                    return false;
                };
                match self.receiver(object) {
                    Some(Receiver::Static(owner) | Receiver::Value(Type::Class(owner, _))) => self
                        .index
                        .constant_field(&owner, self.file.text_of(field), &near, strict, 0),
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// The value of a compile-time constant string expression.
    pub fn constant_string(&self, expression: Node) -> Option<String> {
        let expression = unwrap(expression);
        match expression.kind() {
            "string_literal" => literal_text(self.file, expression),
            "binary_expression" if self.file.text_of(expression.field("operator")?) == "+" => {
                self.folded_string(expression)
            }
            "identifier" => match self.binding(expression, self.file.text_of(expression))? {
                Binding::Field(_, _, field) => field.constant.clone(),
                Binding::Local(_) => None,
            },
            "field_access" => {
                let field = self.file.text_of(expression.field("field")?);
                match self.receiver(expression.field("object")?)? {
                    Receiver::Static(owner) | Receiver::Value(Type::Class(owner, _)) => {
                        self.index.field(&owner, field)?.1.constant.clone()
                    }
                    Receiver::Value(_) => None,
                }
            }
            "ternary_expression" => {
                let holds = self.constant_boolean(expression.field("condition")?)?;
                let consequence = self.constant_string(expression.field("consequence")?)?;
                let alternative = self.constant_string(expression.field("alternative")?)?;
                Some(if holds { consequence } else { alternative })
            }
            _ => None,
        }
    }

    /// The value of a constant `boolean` expression made of literals, constant fields and the boolean operators.
    pub fn constant_boolean(&self, expression: Node) -> Option<bool> {
        let expression = unwrap(expression);
        let read = |field: &Field| {
            (field.kind == Type::Primitive("boolean"))
                .then(|| field.constant.as_deref().map(|value| value == "true"))
                .flatten()
        };
        match expression.kind() {
            "true" => Some(true),
            "false" => Some(false),
            "unary_expression" if self.file.text_of(expression.field("operator")?) == "!" => {
                self.constant_boolean(expression.field("operand")?).map(|value| !value)
            }
            "binary_expression" => self.folded_boolean(expression),
            "identifier" | "field_access" => read(self.constant_field_of(expression)?),
            _ => None,
        }
    }

    /// The field a name or field access reads, when it is a field.
    fn constant_field_of(&self, expression: Node) -> Option<&Field> {
        match expression.kind() {
            "identifier" => match self.binding(expression, self.file.text_of(expression))? {
                Binding::Field(_, _, field) => Some(field),
                Binding::Local(_) => None,
            },
            "field_access" => {
                let name = self.file.text_of(expression.field("field")?);
                match self.receiver(expression.field("object")?)? {
                    Receiver::Static(owner) | Receiver::Value(Type::Class(owner, _)) => {
                        Some(self.index.field(&owner, name)?.1)
                    }
                    Receiver::Value(_) => None,
                }
            }
            _ => None,
        }
    }

    /// The value of a constant numeric or `char` expression made of literals, constant fields, casts to primitive
    /// types and the numeric operators.
    pub fn constant_number(&self, expression: Node) -> Option<Constant> {
        let expression = unwrap(expression);
        let operand = |name| expression.field(name).and_then(|operand| self.constant_number(operand));
        match expression.kind() {
            "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal" => {
                Some(literal(self.file.text_of(expression), true).constant())
            }
            "decimal_floating_point_literal" | "hex_floating_point_literal" => {
                Some(literal(self.file.text_of(expression), false).constant())
            }
            "character_literal" => char_value(self.file.text_of(expression)).map(|code| Constant::Char(code as u16)),
            "unary_expression" => unary(self.file.text_of(expression.field("operator")?), operand("operand")?)
                .filter(|value| !matches!(value, Constant::Bool(_))),
            "binary_expression" => self.folded_number(expression),
            "ternary_expression" => {
                let (first, second) = (operand("consequence")?, operand("alternative")?);
                let same = std::mem::discriminant(&first) == std::mem::discriminant(&second);
                same.then_some(())?;
                Some(if self.constant_boolean(expression.field("condition")?)? {
                    first
                } else {
                    second
                })
            }
            "cast_expression" => {
                let kind = expression
                    .field("type")
                    .filter(|kind| kind.kind() == "integral_type" || kind.kind() == "floating_point_type")?;
                cast(self.file.text_of(kind), operand("value")?)
            }
            "identifier"
                if matches!(
                    self.binding(expression, self.file.text_of(expression)),
                    Some(Binding::Local(_))
                ) =>
            {
                self.local_constant(expression)
            }
            "identifier" | "field_access" => {
                let field = self.constant_field_of(expression)?;
                let number = field.number?;
                Some(match &field.kind {
                    Type::Primitive("int" | "short" | "byte") => Constant::Int(number as i32),
                    Type::Primitive("char") => Constant::Char(number as u16),
                    Type::Primitive("long") => Constant::Long(number),
                    Type::Primitive("float") => Constant::Float(f32::from_bits(number as u32)),
                    Type::Primitive("double") => Constant::Double(f64::from_bits(number as u64)),
                    _ => return None,
                })
            }
            _ => None,
        }
    }

    /// The `String` constants of final fields of a class that read other constants or choose between constants:
    /// the values `members` could not see while the classes they read were still being filled in.
    pub fn later_constants(&self, declaration: Node, info: &ClassInfo) -> Vec<(String, String)> {
        let Some(body) = declaration.field("body") else {
            return Vec::new();
        };
        let mut members = children(body);
        members.extend(
            children(body)
                .into_iter()
                .filter(|child| child.kind() == "enum_body_declarations")
                .flat_map(children),
        );
        let mut found = Vec::new();
        for member in members
            .into_iter()
            .filter(|member| matches!(member.kind(), "field_declaration" | "constant_declaration"))
        {
            if !(info.is_interface || super::super::helpers::has_modifier(member, "final")) {
                continue;
            }
            for declarator in super::super::helpers::declarators(member) {
                let (Some(name), Some(value)) = (declarator.field("name"), declarator.field("value")) else {
                    continue;
                };
                let name = self.file.text_of(name);
                let open = info.fields.iter().any(|field| {
                    field.name == name && field.constant.is_none() && field.kind.name() == "java.lang.String"
                });
                if let Some(constant) = open.then(|| self.constant_string(value)).flatten() {
                    found.push((name.to_string(), constant));
                }
            }
        }
        found
    }

    /// Whether a pattern variable with this name is declared before the usage in a method or class body around it,
    /// whatever its flow scope: the name may then mean that variable rather than a field.
    pub fn pattern_named_before(&self, usage: Node, name: &str) -> bool {
        self.pattern_scopes(usage).iter().any(|listed| {
            listed
                .iter()
                .any(|(start, known, _)| *start < usage.start_byte() && known == name)
        })
    }

    /// Whether the name surely means a pattern variable: the usage is in the `then` branch of an `if`, or the right
    /// of an `&&`, whose condition declares it with a plain `instanceof`, with no class body in between.
    pub fn surely_pattern(&self, usage: Node, name: &str) -> bool {
        let declares = |condition: Node| -> bool {
            let mut pending = vec![condition];
            while let Some(node) = pending.pop() {
                match node.kind() {
                    "parenthesized_expression" if unwrap(node) != node => pending.push(unwrap(node)),
                    "binary_expression" if node.field("operator").is_some_and(|op| self.file.text_of(op) == "&&") => {
                        pending.extend(node.field("left"));
                        pending.extend(node.field("right"));
                    }
                    "instanceof_expression"
                        if node.field("name").is_some_and(|named| self.file.text_of(named) == name) =>
                    {
                        return true;
                    }
                    _ => {}
                }
            }
            false
        };
        let mut inner = usage;
        let mut at = crate::engine::source::parent(usage);
        while let Some(node) = at {
            match node.kind() {
                "class_body" | "enum_body" | "interface_body" | "record_declaration" => return false,
                "if_statement" if node.field("consequence").is_some_and(|then| then.id() == inner.id()) => {
                    if node.field("condition").is_some_and(declares) {
                        return true;
                    }
                }
                "binary_expression"
                    if node.field("right").is_some_and(|right| right.id() == inner.id())
                        && node.field("operator").is_some_and(|op| self.file.text_of(op) == "&&")
                        && node.field("left").is_some_and(declares) =>
                {
                    return true;
                }
                _ => {}
            }
            inner = node;
            at = crate::engine::source::parent(node);
        }
        false
    }

    pub fn pattern_variable(&self, usage: Node, name: &str) -> Option<Type> {
        for listed in self.pattern_scopes(usage) {
            let mut declared = listed
                .iter()
                .filter(|(start, known, _)| *start < usage.start_byte() && known == name)
                .peekable();
            if declared.peek().is_none() {
                continue;
            }
            if !self.in_guards
                && listed.iter().any(|(start, known, _)| {
                    known == name && *start < usage.start_byte() && !self.pattern_visible(*start, usage)
                })
            {
                return None;
            }
            return declared.last().and_then(|(_, _, kind)| kind.clone());
        }
        None
    }

    /// The pattern variables of each method, constructor or class body around a usage, nearest first.
    fn pattern_scopes(&self, usage: Node) -> Vec<std::rc::Rc<Vec<(usize, String, Option<Type>)>>> {
        let mut scopes = Vec::new();
        let mut at = usage;
        while let Some((scope, listed)) = self.patterns_around(at) {
            scopes.push(listed);
            at = scope;
        }
        scopes
    }

    /// The declared type of the record component a `var` pattern binds, read from the record's accessor.
    pub fn record_component(&self, component: Node) -> Option<Type> {
        let body = crate::engine::source::parent(component)?;
        let record = crate::engine::source::parent(body)?;
        let mut cursor = body.walk();
        let position = body
            .named_children(&mut cursor)
            .filter(|part| !part.kind().ends_with("comment"))
            .position(|part| part == component)?;
        let written = record.named_child(0)?;
        let owner = self.type_node(written)?;
        let fields = self.index.record_components(&owner.erased().name())?;
        fields.get(position).cloned()
    }

    /// The record a pattern component belongs to and the name of the component it reads, from the record's fields.
    pub fn record_accessor(&self, component: Node) -> Option<(String, String)> {
        let body = crate::engine::source::parent(component)?;
        let record = crate::engine::source::parent(body)?;
        let mut cursor = body.walk();
        let position = body
            .named_children(&mut cursor)
            .filter(|part| !part.kind().ends_with("comment"))
            .position(|part| part == component)?;
        let owner = self.type_node(record.named_child(0)?)?.erased().name();
        let fields = &self.index.get(&owner)?.fields;
        let name = fields
            .iter()
            .filter(|field| field.flags & super::model::flag::STATIC == 0)
            .nth(position)?
            .name
            .clone();
        Some((owner, name))
    }

    pub fn receiver(&self, object: Node) -> Option<Receiver> {
        let object = unwrap(object);
        if matches!(object.kind(), "identifier" | "field_access" | "scoped_identifier") {
            if let Some(kind) = self.type_of(object) {
                return Some(Receiver::Value(self.plain(kind)));
            }
            let text: String = self.file.text_of(object).split_whitespace().collect();
            let first = text.split('.').next().unwrap_or_default();
            let like_type = text
                .rsplit('.')
                .next()
                .is_some_and(|last| last.starts_with(char::is_uppercase));
            if self.binding(object, first).is_none() {
                // A class named in lower case (`Lib.pam_response`) counts too once it is a class the index knows.
                let named = self.class_name(object, &text).filter(|name| self.index.has(name));
                if like_type
                    || named.as_ref().is_some_and(|name| {
                        self.index
                            .get(name)
                            .is_some_and(|info| info.name.ends_with(text.rsplit('.').next().unwrap_or_default()))
                    })
                {
                    return named.map(Receiver::Static);
                }
            }
            return None;
        }
        self.type_of(object).map(|kind| Receiver::Value(self.plain(kind)))
    }

    fn fits(&self, shape: &Shape, formal: &Type, strict: bool) -> bool {
        match (shape, formal) {
            (Shape::Unknown, _) => true,
            (Shape::Free(_), Type::Primitive(_)) => !strict,
            (Shape::Free(bound), _) => {
                bound.name() == OBJECT || self.assignable(formal, bound, false) || self.assignable(bound, formal, false)
            }
            (Shape::Typed(kind), _) => self.assignable(kind, formal, strict),
            (Shape::Function(..), Type::Class(name, _)) if name == OBJECT => false,
            (Shape::Function(..), Type::Class(name, _)) if name == "?" || !self.index.has(name) => true,
            (Shape::Function(arity, plain, valued, primitive, returned), Type::Class(name, _)) => {
                self.index.functional_method(name).is_some_and(|(_, method)| {
                    // A result that is a type variable (`Callable<T>`) takes the boxed value in the first phase too, so `submit(this::count)`
                    // with an `int` result picks `submit(Callable<T>)`; only a concrete boxed result (`Supplier<Integer>`) waits.
                    let unboxed = strict
                        && *primitive
                        && !matches!(method.returns, Type::Primitive(_))
                        && !matches!(method.generic_returns, Type::Variable(_));
                    let declared = !method.generic_returns.mentions_variable() && method.returns.is_class_or_array();
                    let taken = !declared || returned.iter().all(|result| self.takes(&method.returns, result));
                    let fitting = if method.returns == Type::Primitive("void") {
                        *plain
                    } else {
                        *valued && !unboxed && taken
                    };
                    fitting && (arity.is_empty() || arity.contains(&method.parameters.len()))
                })
            }
            (Shape::Function(..), _) => false,
        }
    }

    /// Whether code in this file can see `method`: a private one only inside the top-level class that declares it, a
    /// package-private one only from its package, a protected one also from a subclass.
    fn visible(&self, class: &ClassInfo, method: &Method) -> bool {
        if method.is_private {
            return self.declares_top_level(class);
        }
        if class.package == self.scope.package {
            return true;
        }
        if method.package_private {
            return false;
        }
        method.flags & crate::java::types::model::flag::PROTECTED == 0
            || self
                .scope
                .names
                .values()
                .any(|own| self.index.is_subtype(own, &class.name))
    }

    /// Whether the call being picked is written inside the top-level class that `class` is or sits in; outside a
    /// pick, whether this file declares that class.
    fn declares_top_level(&self, class: &ClassInfo) -> bool {
        let inside = class.name.strip_prefix(self.scope.package.as_str());
        let top = inside.and_then(|inside| inside.trim_start_matches('.').split('.').next());
        class.package == self.scope.package
            && named_children(self.file.tree.root_node()).into_iter().any(|declared| {
                let around = |at| declared.start_byte() <= at && at < declared.end_byte();
                let name = declared
                    .child_by_field_name("name")
                    .filter(|_| self.site.get().is_none_or(around));
                name.is_some_and(|name| Some(self.file.text_of(name)) == top)
            })
    }

    /// The three phases of overload resolution: without boxing, with boxing, with variable arity.
    fn applicable(&self, method: &Method, formals: &[Type], shapes: &[Shape], phase: u8) -> bool {
        if phase < 2 {
            return shapes.len() == formals.len()
                && shapes
                    .iter()
                    .zip(formals)
                    .enumerate()
                    .all(|(position, (shape, formal))| self.fits_at(method, position, shape, formal, phase == 0));
        }
        let Some((Type::Array(element), fixed)) = formals.split_last().filter(|_| method.varargs) else {
            return false;
        };
        shapes.len() >= fixed.len()
            && shapes.iter().enumerate().all(|(position, shape)| {
                self.fits_at(method, position, shape, fixed.get(position).unwrap_or(element), false)
            })
    }

    /// A lambda never fits a parameter declared `Object`, but does fit one declared as a type variable that erases to it.
    fn fits_at(&self, method: &Method, position: usize, shape: &Shape, formal: &Type, strict: bool) -> bool {
        let variable = matches!(shape, Shape::Function(..))
            && formal.name() == OBJECT
            && method
                .generic_parameters
                .get(position.min(method.generic_parameters.len().saturating_sub(1)))
                .is_some_and(|generic| {
                    matches!(generic, Type::Variable(_))
                        || matches!(generic, Type::Array(inner) if matches!(**inner, Type::Variable(_)))
                });
        variable || self.fits(shape, formal, strict)
    }

    pub fn assignable(&self, from: &Type, to: &Type, strict: bool) -> bool {
        match (from, to) {
            (_, Type::Class(name, _)) if name == "?" => true,
            (Type::Class(name, _), _) if name == "?" => true,
            (Type::Variable(_) | Type::Wildcard, _) | (_, Type::Variable(_) | Type::Wildcard) => true,
            (Type::Null, Type::Primitive(_)) => false,
            (Type::Null, _) => true,
            (Type::Primitive(a), Type::Primitive(b)) => a == b || widens(a, b),
            (Type::Primitive(_), Type::Class(..)) | (Type::Class(..), Type::Primitive(_)) if strict => false,
            (Type::Primitive(a), Type::Class(name, _)) => {
                boxed(name) == Some(*a)
                    || matches!(
                        name.as_str(),
                        OBJECT | "java.lang.Number" | "java.io.Serializable" | "java.lang.Comparable"
                    )
            }
            (Type::Class(name, _), Type::Primitive(b)) => {
                boxed(name).is_some_and(|a| a == *b || self.assignable(&Type::Primitive(a), to, false))
            }
            (Type::Class(a, _), Type::Class(b, _)) => self.index.is_subtype(a, b) || !self.index.complete(a),
            (Type::Array(a), Type::Array(b)) => {
                a == b
                    || (!matches!(**a, Type::Primitive(_))
                        && !matches!(**b, Type::Primitive(_))
                        && self.assignable(a, b, true))
            }
            (Type::Array(_), Type::Class(name, _)) => {
                matches!(name.as_str(), OBJECT | "java.lang.Cloneable" | "java.io.Serializable")
            }
            _ => false,
        }
    }

    /// The type of the body of a lambda without parameters whose body is one expression.
    fn plain_body(&self, lambda: Node) -> Option<Type> {
        let empty = lambda
            .field("parameters")
            .is_some_and(|list| list.kind() != "identifier" && list.named_child_count() == 0);
        let body = lambda.field("body").filter(|body| empty && body.kind() != "block")?;
        if !self.claim(lambda) {
            return None;
        }
        let kind = if body.kind() == "method_invocation" {
            self.resolve_call(body)
                .map(|call| call.method.returns.clone())
                .filter(|kind| matches!(kind, Type::Primitive(_)))
        } else {
            self.type_of(body).filter(|kind| matches!(kind, Type::Primitive(_)))
        };
        self.busy.borrow_mut().remove(&lambda.id());
        kind
    }

    fn shapes(&self, call: Node) -> Vec<Shape> {
        let nested = self.resolving.borrow().get(&call.id()).is_some_and(|turns| *turns >= 2);
        call_arguments(call)
            .into_iter()
            .map(|argument| {
                let argument = unwrap(argument);
                match argument.kind() {
                    "method_reference" => {
                        let forms = self.reference_forms(argument);
                        let arities: Vec<usize> = forms.iter().map(|(count, _)| *count).collect();
                        let primitive =
                            arities == [0] && matches!(self.reference_result(argument, &[]), Some(Type::Primitive(_)));
                        // A reference to void methods only stands for a function without a result: javac picks
                        // `submit(Runnable)` over `submit(Callable<T>)` for `submit(task::run)`.
                        let valued = forms.is_empty() || forms.iter().any(|(_, void)| !void);
                        Shape::Function(arities, true, valued, primitive, Vec::new())
                    }
                    "lambda_expression" => {
                        let (plain, valued) = lambda_results(argument);
                        let body = if plain && valued {
                            self.plain_body(argument)
                        } else {
                            None
                        };
                        let valued = valued && body != Some(Type::Primitive("void"));
                        let returned = if valued {
                            self.lambda_returns(argument)
                        } else {
                            Vec::new()
                        };
                        Shape::Function(
                            argument
                                .field("parameters")
                                .map(|list| {
                                    if list.kind() == "identifier" {
                                        1
                                    } else {
                                        crate::engine::source::named_children(list)
                                            .iter()
                                            .filter(|part| !part.kind().ends_with("comment"))
                                            .count()
                                    }
                                })
                                .into_iter()
                                .collect(),
                            plain,
                            valued,
                            plain && matches!(body, Some(Type::Primitive(_))),
                            returned,
                        )
                    }
                    "ternary_expression"
                        if ["consequence", "alternative"].iter().any(|branch| {
                            argument
                                .field(branch)
                                .is_some_and(|part| FUNCTIONS.contains(&unwrap(part).kind()))
                        }) =>
                    {
                        Shape::Function(Vec::new(), true, true, false, Vec::new())
                    }
                    _ if self.is_busy(argument) => self.erased_result(argument).map_or(Shape::Unknown, Shape::Typed),
                    _ if nested => self
                        .settled(argument, Guard::Picked(call.id()))
                        .map_or(Shape::Unknown, |kind| {
                            self.shaped(argument, self.passed(argument, kind))
                        }),
                    _ => self.type_of(argument).map_or(Shape::Unknown, |kind| {
                        self.shaped(argument, self.passed(argument, kind))
                    }),
                }
            })
            .collect()
    }

    /// The class a call gives whatever its type variables stand for: enough to pick among overloads while the
    /// type arguments still wait for the context.
    fn erased_result(&self, argument: Node) -> Option<Type> {
        if argument.kind() == "object_creation_expression" {
            return self.written_creation(argument).map(|written| written.erased());
        }
        if argument.kind() != "method_invocation" {
            return None;
        }
        let resolved = self.resolve_call(argument)?;
        let named = matches!(&resolved.method.generic_returns, Type::Class(name, _) if name != "?");
        named.then(|| resolved.method.returns.clone())
    }

    /// The shapes once more, with nothing said about arguments whose type only their target decides: calls of a
    /// generic method whose result is a type variable that none of its parameters mention.
    fn loosened(&self, call: Node, shapes: &[Shape]) -> Option<Vec<Shape>> {
        let mut changed = false;
        let mut loose = Vec::new();
        for (argument, shape) in call_arguments(call).into_iter().zip(shapes) {
            let argument = unwrap(argument);
            let free = if matches!(shape, Shape::Typed(_))
                && argument.kind() == "method_invocation"
                && argument.child_by_field_name("type_arguments").is_none()
            {
                self.resolve_call(argument)
                    .and_then(|inner| match &inner.method.generic_returns {
                        Type::Variable(name)
                            if !inner.method.generic_parameters.iter().any(|kind| mentions(kind, name)) =>
                        {
                            let at = inner.method.type_parameters.iter().position(|known| known == name)?;
                            Some(inner.method.type_bounds.get(at).cloned().unwrap_or(Type::class(OBJECT)))
                        }
                        _ => None,
                    })
            } else {
                None
            };
            changed |= free.is_some();
            loose.push(free.map_or_else(|| shape.clone(), Shape::Free));
        }
        changed.then_some(loose)
    }

    fn step(&self) {
        self.work.set(self.work.get() + 1);
        #[cfg(test)]
        self.steps.set(self.steps.get() + 1);
    }

    /// Counts one step of work and tells whether the question in progress has used up its share.
    fn spent(&self) -> bool {
        self.step();
        self.work.get() > WORK_LIMIT
    }

    /// The method a call resolves to when its receiver is taken to have the class `owner`, nearest declaration first.
    pub fn resolve_call_on(&self, call: Node, owner: &str) -> Option<Call> {
        let name = self.file.text_of(call.field("name")?);
        let shapes = self.shapes(call);
        let candidates = self.index.methods(owner, name);
        self.in_turn(call, || self.select(Type::class(owner), &candidates, &shapes))
    }

    /// The method a call resolves to, when name, receiver and argument types leave one candidate.
    pub fn resolve_call(&self, call: Node) -> Option<Call> {
        if let Some(known) = self.calls.borrow().get(&call.id()) {
            return known.as_deref().cloned();
        }
        let outside = self.depth.get() == 0 && self.resolving.borrow().is_empty() && self.busy.borrow().is_empty();
        if outside {
            self.work.set(0);
        }
        let skipped = self.skipped.get();
        let found = self.resolve_call_now(call);
        if outside && self.skipped.get() == skipped && self.work.get() <= WORK_LIMIT {
            self.calls
                .borrow_mut()
                .insert(call.id(), found.clone().map(std::rc::Rc::new));
        }
        found
    }

    fn resolve_call_now(&self, call: Node) -> Option<Call> {
        if self.spent() {
            return None;
        }
        self.in_turn(call, || self.pick_call(call, Self::select))
    }

    /// `resolve_call`, and when the arguments of unknown type leave several candidates, the one PMD takes: the first
    /// of the most specific ones, which PMD keeps as a failed choice.
    pub fn resolve_call_as_pmd(&self, call: Node) -> Option<Call> {
        if let Some(found) = self.resolve_call(call) {
            return Some(found);
        }
        if self.depth.get() == 0 && self.resolving.borrow().is_empty() && self.busy.borrow().is_empty() {
            self.work.set(0);
        }
        if self.spent() {
            return None;
        }
        self.in_turn(call, || self.pick_call(call, Self::select_as_pmd))
    }

    fn pick_call(
        &self,
        call: Node,
        select: fn(&Self, Type, &[(&ClassInfo, &Method)], &[Shape]) -> Option<Call>,
    ) -> Option<Call> {
        let name = self.file.text_of(call.field("name")?);
        let shapes = self.shapes(call);
        let mut raw = false;
        let qualified_super = children(call).iter().any(|part| part.kind() == "super");
        let owners: Vec<Type> = if let Some(object) = call.field("object") {
            match self.receiver(object)? {
                Receiver::Static(owner) if qualified_super => match self.index.get(&owner) {
                    Some(info) if info.is_interface => vec![Type::class(&owner)],
                    _ => vec![self.type_of_super(&owner)?],
                },
                Receiver::Value(owner @ (Type::Class(..) | Type::Variable(_))) => {
                    let owner = self.member_owner(object, owner, name, true);
                    raw = self.raw(&owner);
                    vec![owner]
                }
                Receiver::Static(owner) => vec![Type::class(&owner)],
                Receiver::Value(Type::Array(_)) => vec![Type::class(OBJECT)],
                Receiver::Value(_) => return None,
            }
        } else {
            let mut owners: Vec<Type> = enclosing_types(self.scope, call)
                .iter()
                .map(|owner| self.own_type(owner))
                .collect();
            for owner in self.scope.static_single.get(name).into_iter().flatten() {
                owners.push(Type::class(&self.class_name(call, owner).unwrap_or(owner.clone())));
            }
            owners.extend(self.scope.static_on_demand.iter().map(|owner| Type::class(owner)));
            owners
        };
        // Several static imports can bring the same name from different classes: the first that fits wins.
        let imported =
            call.field("object").is_none() && self.scope.static_single.get(name).is_some_and(|from| from.len() > 1);
        for owner in owners {
            let mut candidates = self.index.methods(&owner.name(), name);
            if candidates.is_empty() {
                continue;
            }
            if imported && self.scope.static_single[name].contains(&owner.name()) {
                candidates = self.scope.static_single[name]
                    .iter()
                    .flat_map(|from| self.index.methods(from, name))
                    .collect();
                let chosen = select(self, owner, &candidates, &shapes)?;
                return Some(Call {
                    receiver: Type::class(&chosen.declaring),
                    ..chosen
                });
            }
            let strict = select(self, owner.clone(), &candidates, &shapes);
            let found = strict.or_else(|| {
                self.loosened(call, &shapes)
                    .and_then(|loose| select(self, owner.clone(), &candidates, &loose))
            });
            return found.map(|call| Call {
                raw: raw || (!call.method.is_static && self.index.seen_raw(&owner, &call.declaring)),
                ..call
            });
        }
        None
    }

    /// What a call can throw by the `throws` clause of its method or constructor, erased; a type variable of the
    /// method stands for what this call makes of it, or for itself when the call does not say.
    pub fn call_throws(&self, call: Node) -> Option<Vec<Type>> {
        let (resolved, _) = self.call_formals(call)?;
        if resolved
            .method
            .throws
            .iter()
            .all(|thrown| matches!(thrown, Type::Class(..)))
        {
            return Some(resolved.method.throws.iter().map(Type::erased).collect());
        }
        let map = if resolved.raw {
            Bindings::default()
        } else {
            self.call_map(&resolved, call, true)
        };
        let method = &resolved.method;
        let listed = method.throws.iter().map(|thrown| {
            let fitted = thrown.substitute(&map);
            // A type variable that stayed at its bound was not decided by the arguments we can read: a lambda body
            // decides it.
            let own = matches!(thrown, Type::Variable(name) if method.type_parameters.contains(name));
            let bound = method
                .type_parameters
                .iter()
                .position(|name| *name == thrown.name())
                .and_then(|at| method.type_bounds.get(at));
            if own && (call.child_by_field_name("type_arguments").is_none() && Some(&fitted.erased()) == bound) {
                return None;
            }
            Some(if matches!(fitted, Type::Class(..)) {
                fitted.erased()
            } else {
                fitted
            })
        });
        listed.collect()
    }

    /// `select`, and when arguments of unknown type leave several candidates, PMD's choice.
    fn select_as_pmd(&self, owner: Type, candidates: &[(&ClassInfo, &Method)], shapes: &[Shape]) -> Option<Call> {
        if let Some(found) = self.select(owner.clone(), candidates, shapes) {
            return Some(found);
        }
        if !shapes.iter().any(|shape| matches!(shape, Shape::Unknown)) {
            return None;
        }
        let visible: Vec<(&ClassInfo, &Method)> = self
            .fitting(candidates, shapes)
            .iter()
            .filter(|(class, method)| self.visible(class, method))
            .copied()
            .collect();
        for phase in 0..3 {
            let is_applicable = |(class, method): &(&ClassInfo, &Method)| {
                let formals: Vec<Type> = if method.type_parameters.is_empty() {
                    let map = self.member_map(&owner, &class.name);
                    let generic = method.generic_parameters.iter();
                    generic.map(|generic| generic.substitute(&map)).collect()
                } else {
                    method.parameters.clone()
                };
                self.applicable(method, &formals, shapes, phase)
            };
            let applicable = visible.iter().copied().filter(is_applicable).collect::<Vec<_>>();
            if let Some((class, method)) = self.unbeaten(&applicable, select::Phase { shapes, number: phase }) {
                return Some(Call {
                    raw: false,
                    receiver: owner,
                    declaring: class.name.clone(),
                    method: method.clone(),
                });
            }
        }
        None
    }

    /// javac's choice among `candidates` for arguments of the given types, as for a method reference.
    pub fn select_typed(&self, owner: Type, candidates: &[(&ClassInfo, &Method)], taken: &[Type]) -> Option<Call> {
        let shapes: Vec<Shape> = taken
            .iter()
            .cloned()
            .map(|kind| Shape::Typed(calls::without_arguments(kind)))
            .collect();
        self.select(owner, candidates, &shapes)
    }

    /// The constructor a `new` expression calls. With a diamond, the class's type parameters are inferred like a method's.
    pub fn resolve_constructor(&self, creation: Node) -> Option<Call> {
        if let Some(known) = self.calls.borrow().get(&creation.id()) {
            return known.as_deref().cloned();
        }
        let outside = self.depth.get() == 0 && self.resolving.borrow().is_empty() && self.busy.borrow().is_empty();
        if outside {
            self.work.set(0);
        }
        let skipped = self.skipped.get();
        let found = self.resolve_constructor_now(creation);
        if outside && self.skipped.get() == skipped && self.work.get() <= WORK_LIMIT {
            self.calls
                .borrow_mut()
                .insert(creation.id(), found.clone().map(std::rc::Rc::new));
        }
        found
    }

    fn resolve_constructor_now(&self, creation: Node) -> Option<Call> {
        if self.spent() {
            return None;
        }
        self.in_turn(creation, || self.pick_constructor(creation))
    }

    fn pick_constructor(&self, creation: Node) -> Option<Call> {
        let owner = self.written_creation(creation)?;
        let info = self.index.get(&owner.name())?;
        let mut call = if info.is_interface && children(creation).iter().any(|part| part.kind() == "class_body") {
            let void = Type::Primitive("void");
            let method = Method::from(MethodParts {
                name: "<init>".to_string(),
                parameters: Vec::new(),
                returns: void.clone(),
                generic_parameters: Vec::new(),
                generic_returns: void,
                type_parameters: Vec::new(),
                type_bounds: Vec::new(),
                package_private: false,
                is_abstract: false,
                is_static: false,
                is_private: false,
                varargs: false,
                shown: String::new(),
                nullable_parameters: 0,
                flags: 0,
                throws: Vec::new(),
                names: Vec::new(),
                detail: Default::default(),
                contract: String::new(),
                starts: false,
            });
            Call {
                raw: false,
                receiver: owner,
                declaring: info.name.clone(),
                method,
            }
        } else {
            let candidates: Vec<(&ClassInfo, &Method)> = info
                .methods
                .iter()
                .filter(|method| method.name == "<init>")
                .map(|method| (info, method))
                .collect();
            self.select(owner, &candidates, &self.shapes(creation))?
        };
        // A diamond makes the type's own parameters the call's, so the place the creation stands in decides them; an
        // interface's anonymous class, with no constructor of its own, needs that as much as a class does.
        if matches!(&call.receiver, Type::Class(_, given) if given.is_empty()) {
            call.method
                .type_parameters
                .extend(info.type_parameters.iter().map(|(name, _)| name.clone()));
            call.method
                .type_bounds
                .extend(info.type_parameters.iter().map(|(_, bound)| bound.clone()));
        }
        Some(call)
    }

    /// The class a creation names. `outer.new Inner()` looks `Inner` up among the member classes of the type of
    /// `outer` and its supertypes.
    pub(super) fn written_creation(&self, creation: Node) -> Option<Type> {
        let kind = creation.field("type")?;
        let before_new = children(creation).into_iter().take_while(|part| part.kind() != "new");
        let outer = before_new
            .filter(|part| part.is_named() && !part.kind().ends_with("comment") && !part.kind().ends_with("annotation"))
            .last();
        let Some(outer) = outer else {
            return self.type_node(kind);
        };
        let base = if kind.kind() == "generic_type" {
            *crate::engine::source::named_children(kind).first()?
        } else {
            kind
        };
        let simple = self.file.text_of(base);
        let Some(owner) = self.type_of(outer).map(|kind| kind.name()) else {
            return self.type_node(kind);
        };
        let found = self
            .index
            .lineage(&owner)
            .iter()
            .map(|class| format!("{class}.{simple}"))
            .find(|name| self.index.has(name));
        let Some(name) = found else { return self.type_node(kind) };
        let given = match children(kind).into_iter().find(|part| part.kind() == "type_arguments") {
            Some(list) => crate::engine::source::named_children(list)
                .into_iter()
                .map(|argument| self.type_node(argument).unwrap_or(Type::class("?")))
                .collect(),
            None => Vec::new(),
        };
        Some(Type::Class(name, given))
    }

    fn created_type(&self, creation: Node) -> Option<Type> {
        let written = self.written_creation(creation)?;
        let Some(info) = self
            .index
            .get(&written.name())
            .filter(|info| !info.type_parameters.is_empty())
        else {
            return Some(written);
        };
        if !matches!(&written, Type::Class(_, given) if given.is_empty()) {
            return Some(written);
        }
        // `new ArrayList()` without a diamond stays raw.
        if creation.field("type").is_none_or(|kind| kind.kind() != "generic_type") {
            return Some(written);
        }
        if self.as_declared
            && let Some(found) = self.solved_call(creation)
        {
            return Some(found);
        }
        let Some(call) = self.resolve_constructor(creation) else {
            return Some(self.diamond_from_target(creation, info).unwrap_or(written));
        };
        let map = self.call_map(&call, creation, true);
        let inferred: Vec<Type> = info
            .type_parameters
            .iter()
            .map(|(name, _)| Type::Variable(name.clone()).substitute(&map))
            .collect();
        // PMD leaves the type raw when a type parameter bounded by the class itself, `B extends X<B>`, stays undecided.
        let circular = info
            .type_parameters
            .iter()
            .zip(&inferred)
            .any(|((_, bound), found)| bound.name() == written.name() && found == bound);
        if circular || inferred.iter().any(|kind| !self.usable(creation, kind)) {
            Some(written)
        } else {
            Some(Type::Class(written.name(), inferred))
        }
    }

    /// The type of a diamond whose constructor is not known, an argument's type being unknown: the type the place
    /// asks for decides the type arguments, as PMD infers them.
    fn diamond_from_target(&self, creation: Node, info: &ClassInfo) -> Option<Type> {
        if !call_arguments(creation)
            .into_iter()
            .any(|argument| self.is_busy(unwrap(argument)) || self.type_of(argument).is_none())
        {
            return None;
        }
        if !self.claim(creation) {
            return None;
        }
        let wanted = self.target(creation, true);
        // The second resolver keeps bounded wildcards; it starts with what this one is already working on, so that
        // it does not come back to this creation.
        let wildcards = self.wildcards();
        wildcards.busy.borrow_mut().extend(self.busy.borrow().iter().copied());
        self.busy.borrow_mut().remove(&creation.id());
        let Some(wanted @ Type::Class(..)) = wanted else {
            return None;
        };
        // PMD leaves the type arguments open when the place asks for a wildcard.
        if wildcards
            .target(creation, true)
            .is_none_or(|written| written.has_wildcard())
        {
            return None;
        }
        let to = wanted.name();
        let variables: Vec<String> = info.type_parameters.iter().map(|(name, _)| name.clone()).collect();
        let made = Type::Class(
            info.name.clone(),
            variables.iter().cloned().map(Type::Variable).collect(),
        );
        let parts = self.index.arguments_as(&made, &to)?;
        let mut map = Bindings::default();
        self.unify(&Type::Class(to.clone(), parts), &wanted, &variables, &mut map);
        let inferred: Option<Vec<Type>> = variables.iter().map(|name| map.get(name).cloned()).collect();
        inferred
            .filter(|inferred| !inferred.iter().any(Type::open))
            .map(|inferred| Type::Class(info.name.clone(), inferred))
    }

    fn unify(&self, pattern: &Type, actual: &Type, variables: &[String], map: &mut Bindings) {
        match (pattern, actual) {
            (_, Type::Null | Type::Wildcard) => {}
            (Type::Bounded(_, part), _) => self.unify(part, &self.plain(actual.clone()), variables, map),
            (Type::Variable(name), _) if variables.contains(name) => {
                if actual.open() && !self.symbolic {
                    return;
                }
                let actual = actual.clone().boxed();
                let joined = match map.get(name) {
                    Some(known @ Type::Class(..))
                        if matches!(actual, Type::Class(..)) && known.erased() != actual.erased() =>
                    {
                        self.shared(known, &actual)
                    }
                    Some(known) => known.clone(),
                    None => actual,
                };
                map.insert(name.clone(), joined);
            }
            (Type::Class(wanted, parts), Type::Class(given, arguments)) if !parts.is_empty() => {
                if arguments.is_empty() && self.index.generic(given) {
                    return;
                }
                for (part, argument) in parts
                    .iter()
                    .zip(self.index.arguments_as(actual, wanted).unwrap_or_default())
                {
                    self.unify(part, &argument, variables, map);
                }
            }
            (Type::Array(part), Type::Array(element)) => self.unify(part, element, variables, map),
            _ => {}
        }
    }

    /// The function type of a functional interface type: parameter types and return type.
    pub fn function_type(&self, target: &Type) -> Option<(Vec<Type>, Type)> {
        let target = &self.function_target(target);
        let (declaring, method) = self.index.functional_method(&target.name())?;
        let map = self.member_map(target, &declaring.name);
        Some((
            method
                .generic_parameters
                .iter()
                .map(|kind| kind.substitute(&map))
                .collect(),
            method.generic_returns.substitute(&map),
        ))
    }

    fn lambda_result(&self, lambda: Node) -> Option<Type> {
        let body = lambda.field("body")?;
        if body.kind() != "block" {
            return self.type_of(body);
        }
        let mut found: Option<Type> = None;
        crate::engine::source::walk(body, |node| {
            // A `return null` says nothing about the type; other returns widen it to what they all are.
            if node.kind() == "return_statement" {
                let nested = crate::engine::source::ancestor(node, &["lambda_expression", "class_body"]);
                if nested.is_some_and(|scope| scope == lambda) {
                    let kind = node.named_child(0).and_then(|value| self.type_of(value));
                    found = match (found.take(), kind) {
                        (None | Some(Type::Null), kind) => kind,
                        (Some(known), None | Some(Type::Null)) => Some(known),
                        (Some(known), Some(kind)) => Some(self.results_joined(known, kind)),
                    };
                }
            }
        });
        found
    }

    /// A type both results fit: the same class with type arguments widened where they differ (`Stream<Foo>` and
    /// `Stream<Object>` give `Stream<Object>`), or the one class the other extends; else the first.
    fn results_joined(&self, known: Type, kind: Type) -> Type {
        if known == kind {
            return known;
        }
        match (&known, &kind) {
            (Type::Class(left, given), Type::Class(right, other)) if left == right && given.len() == other.len() => {
                let arguments = given.iter().zip(other).map(|(a, b)| match (a, b) {
                    _ if a == b => a.clone(),
                    (Type::Class(x, _), Type::Class(y, _)) if self.index.is_subtype(x, y) => b.clone(),
                    (Type::Class(x, _), Type::Class(y, _)) if self.index.is_subtype(y, x) => a.clone(),
                    _ => Type::class(OBJECT),
                });
                Type::Class(left.clone(), arguments.collect())
            }
            (Type::Class(..), Type::Class(..)) => self.shared(&known, &kind),
            (Type::Primitive(_), Type::Class(..)) | (Type::Class(..), Type::Primitive(_)) => {
                self.shared(&known.boxed(), &kind.boxed())
            }
            (Type::Primitive(_), Type::Primitive(_)) if known != kind => self.shared(&known.boxed(), &kind.boxed()),
            _ => known,
        }
    }

    /// The method a method reference names when it is used as a function taking `taken`: the type it is looked up
    /// in, the class that declares it, the method, and whether the first of `taken` stands where its receiver would.
    pub fn reference_method(&self, reference: Node, taken: &[Type]) -> Option<(Type, &'a ClassInfo, &'a Method, bool)> {
        let (owner, value) = self.reference_owner(reference)?;
        let name = self.file.text_of(*children(reference).last()?);
        let created = name == "new";
        let methods: Vec<(&ClassInfo, &Method)> = if created {
            let info = self.index.get(&owner.name())?;
            info.methods
                .iter()
                .filter(|method| method.name == "<init>")
                .map(|method| (info, method))
                .collect()
        } else {
            self.index.methods(&owner.name(), name)
        };
        let offset = |method: &Method| usize::from(!created && !value && method.parameters.len() + 1 == taken.len());
        let fits = |method: &Method, strict: bool| {
            let given = &taken[offset(method).min(taken.len())..];
            given.len() == method.parameters.len()
                && given
                    .iter()
                    .zip(&method.parameters)
                    .all(|(actual, formal)| actual.open() || self.assignable(actual, formal, strict))
        };
        let strictly: Vec<&(&ClassInfo, &Method)> = methods.iter().filter(|(_, method)| fits(method, true)).collect();
        let fitting = if strictly.is_empty() {
            methods.iter().filter(|(_, method)| fits(method, false)).collect()
        } else {
            strictly
        };
        let narrower = |method: &Method, other: &Method| {
            method.parameters.len() == other.parameters.len()
                && method
                    .parameters
                    .iter()
                    .zip(&other.parameters)
                    .all(|(a, b)| self.assignable(a, b, true))
        };
        let (declaring, method) = match fitting.as_slice() {
            [] => {
                let (declaring, first) = methods.first()?;
                if methods.iter().any(|(_, other)| other.returns != first.returns) || !first.type_parameters.is_empty()
                {
                    return None;
                }
                (*declaring, *first)
            }
            [one] => **one,
            several => **several
                .iter()
                .find(|(_, method)| several.iter().all(|(_, other)| narrower(method, other)))?,
        };
        Some((owner, declaring, method, offset(method) == 1))
    }

    /// The type a method reference looks its method up in, and whether that is a value's type.
    pub fn reference_owner(&self, reference: Node) -> Option<(Type, bool)> {
        let first = *children(reference).first()?;
        // `Outer.super::name` parses as a type named `Outer.super`: a value of Outer's superclass, or of the interface.
        let text: String = self.file.text_of(first).split_whitespace().collect();
        if let Some(outer) = text.strip_suffix(".super") {
            let owner = self.class_name(first, outer).filter(|name| self.index.has(name))?;
            let kind = match self.index.get(&owner) {
                Some(info) if info.is_interface => Type::class(&owner),
                _ => self.type_of_super(&owner)?,
            };
            return Some((kind, true));
        }
        Some(match self.receiver(first) {
            Some(Receiver::Value(kind)) => (kind, true),
            Some(Receiver::Static(owner)) => (Type::class(&owner), false),
            None => (self.type_node(*children(reference).first()?)?, false),
        })
    }

    /// The result type of a method reference used as a function taking `taken`.
    fn reference_result(&self, reference: Node, taken: &[Type]) -> Option<Type> {
        if children(reference)
            .last()
            .is_some_and(|name| self.file.text_of(*name) == "new")
        {
            return self.reference_owner(reference).map(|(owner, _)| owner);
        }
        let (owner, declaring, method, unbound) = self.reference_method(reference, taken)?;
        let receiver = match taken.first() {
            Some(first @ Type::Class(given, _)) if unbound && self.index.is_subtype(given, &owner.name()) => {
                first.clone()
            }
            _ => owner,
        };
        let mut map = self.member_map(&receiver, &declaring.name);
        if !method.type_parameters.is_empty() {
            for name in &method.type_parameters {
                map.remove(name);
            }
            let mut inferred = Bindings::default();
            for (pattern, actual) in method
                .generic_parameters
                .iter()
                .zip(taken.iter().skip(usize::from(unbound)))
            {
                self.unify(
                    &pattern.substitute(&map),
                    actual,
                    &method.type_parameters,
                    &mut inferred,
                );
            }
            for (name, bound) in method.type_parameters.iter().zip(&method.type_bounds) {
                inferred.entry(name.clone()).or_insert_with(|| bound.clone());
            }
            map.extend(inferred);
        }
        let kind = method.generic_returns.substitute(&map);
        (!kind.open() && kind != Type::Primitive("void")).then_some(kind)
    }

    /// The parameter counts of the methods a method reference can stand for, each with whether that method is void. A
    /// method named through a type may also take its receiver.
    fn reference_forms(&self, reference: Node) -> Vec<(usize, bool)> {
        if self.file.text_of(reference).replace(' ', "").ends_with("[]::new") {
            return vec![(1, false)];
        }
        let parts = children(reference);
        let (Some(qualifier), Some(name)) = (parts.first(), parts.last().map(|name| self.file.text_of(*name))) else {
            return Vec::new();
        };
        if name == "new" {
            return Vec::new();
        }
        let own = || enclosing_type(self.file, self.scope, reference);
        let around = match qualifier.kind() {
            "this" => own().map(|own| Receiver::Value(self.own_type(&own))),
            "super" => own().and_then(|own| self.type_of_super(&own)).map(Receiver::Value),
            _ => self.receiver(*qualifier),
        };
        let (owner, value) = match around {
            Some(Receiver::Value(kind)) => (kind, true),
            Some(Receiver::Static(owner)) => (Type::class(&owner), false),
            None => match self.type_node(*qualifier) {
                Some(kind) => (kind.erased(), false),
                None => return Vec::new(),
            },
        };
        let mut counts = Vec::new();
        for (_, method) in self.index.methods(&owner.name(), name) {
            if method.varargs {
                return Vec::new();
            }
            counts.push((
                method.parameters.len() + usize::from(!value && !method.is_static),
                method.returns == Type::Primitive("void"),
            ));
        }
        counts
    }

    /// The parameter types of the one method that `value::name` can mean.
    fn reference_parameters(&self, reference: Node) -> Option<(Vec<Type>, bool)> {
        let parts = children(reference);
        let name = self.file.text_of(*parts.last()?);
        let (owner, unbound) = match self.receiver(*parts.first()?)? {
            Receiver::Value(owner) => (owner, false),
            Receiver::Static(class) if !self.index.generic(&class) => (Type::class(&class), true),
            Receiver::Static(_) => return None,
        };
        let methods = self.index.methods(&owner.name(), name);
        let [(declaring, method)] = methods.as_slice() else {
            return None;
        };
        if !method.type_parameters.is_empty() {
            return None;
        }
        let map = self.member_map(&owner, &declaring.name);
        let receiver = (unbound && !method.is_static).then(|| owner.clone());
        Some((
            receiver
                .into_iter()
                .chain(method.generic_parameters.iter().map(|kind| kind.substitute(&map)))
                .collect(),
            unbound,
        ))
    }

    fn is_busy(&self, node: Node) -> bool {
        let busy = self.busy.borrow().contains(&node.id());
        if busy {
            self.refuse(Guard::Busy(node.id()));
        }
        busy
    }

    /// What the type variables of the called method and of its class stand for at this call.
    pub fn call_map(&self, resolved: &Call, call: Node, functions: bool) -> Bindings {
        let turns = *self.mapping.borrow().get(&call.id()).unwrap_or(&0u8);
        self.mapping.borrow_mut().insert(call.id(), turns + 1);
        let map = self.fill_map(resolved, call, functions, turns > 0);
        if turns == 0 {
            self.mapping.borrow_mut().remove(&call.id());
        } else {
            self.mapping.borrow_mut().insert(call.id(), turns);
        }
        map
    }

    /// The type of an argument as first worked out while its call was already being looked at.
    fn settled(&self, argument: Node, guard: Guard) -> Option<Type> {
        self.refuse(guard);
        if let Some(known) = self.loose.borrow().get(&argument.id()) {
            return known.clone();
        }
        let kind = self.type_of(argument);
        self.loose.borrow_mut().insert(argument.id(), kind.clone());
        kind
    }

    /// The anonymous class a `new X() { ... }` expression declares, by the name the file's classes are numbered with.
    fn anonymous_class(&self, creation: Node) -> Option<Type> {
        if creation.kind() != "object_creation_expression"
            || !children(creation).iter().any(|part| part.kind() == "class_body")
        {
            return None;
        }
        self.scope.names.get(&creation.id()).map(|name| Type::class(name))
    }

    /// A case label of a switch over an enum names a constant of that enum.
    fn case_constant(&self, usage: Node, name: &str) -> Option<Type> {
        crate::engine::source::parent(usage).filter(|label| label.kind() == "switch_label")?;
        let switch = crate::engine::source::ancestor(usage, &["switch_expression", "switch_statement"])?;
        let selector = self.type_of(switch.field("condition")?)?;
        self.index.field(&selector.name(), name).is_some().then_some(selector)
    }

    fn call_type(&self, call: Node) -> Option<Type> {
        if self.file.text_of(call.field("name")?) == "clone"
            && call_arguments(call).is_empty()
            && let Some(Receiver::Value(array @ Type::Array(_))) =
                call.field("object").and_then(|object| self.receiver(object))
        {
            return Some(array);
        }
        let resolved = self.resolve_call(call)?;
        if resolved.method.returns == Type::class("?") {
            return None;
        }
        if self.as_declared {
            return self
                .solved_call(call)
                .or_else(|| self.result_as_declared(call, &resolved));
        }
        if resolved.method.is_get_class() {
            return Some(Type::Class(
                "java.lang.Class".to_string(),
                vec![resolved.receiver.erased()],
            ));
        }
        let own = |kind: &Type| {
            self.index
                .get(&resolved.declaring)
                .is_some_and(|info| info.type_parameters.iter().any(|(name, _)| mentions(kind, name)))
        };
        if resolved.raw && own(&resolved.method.generic_returns) {
            return Some(resolved.method.returns.clone());
        }
        let kind = resolved
            .method
            .generic_returns
            .substitute(&self.call_map(&resolved, call, true));
        if matches!(&kind, Type::Variable(name) if !resolved.method.type_parameters.contains(name)) {
            // A type variable of a method or class around the declaration: it stands for its bound.
            return Some(resolved.method.returns.clone());
        }
        if matches!(kind, Type::Variable(_)) {
            return self
                .target(call, false)
                .filter(|target| !target.open())
                .map(Type::boxed);
        }
        (!kind.open()).then_some(kind)
    }

    /// The functional interface type a lambda is checked against.
    pub fn lambda_target(&self, lambda: Node) -> Option<Type> {
        if self.depth.get() == 0 {
            self.work.set(0);
        }
        self.target(lambda, true)
    }

    pub fn returned_type(&self, at: Node) -> Option<Type> {
        let scope = crate::engine::source::ancestor(at, &["lambda_expression", "method_declaration", "class_body"])?;
        match scope.kind() {
            "method_declaration" => {
                let kind = self.type_node(scope.field("type")?)?;
                let extra = scope
                    .field("dimensions")
                    .map_or(0, |d| self.file.text_of(d).matches('[').count());
                Some((0..extra).fold(kind, |kind, _| Type::Array(Box::new(kind))))
            }
            "lambda_expression" => {
                let (_, returned) = self.function_type(&self.target(scope, true)?)?;
                self.usable(scope, &returned).then_some(returned)
            }
            _ => None,
        }
    }

    /// The type the place of an expression asks for, when a declaration, a call, a return or a lambda gives one.
    pub fn expected(&self, expression: Node) -> Option<Type> {
        if self.depth.get() == 0 {
            self.work.set(0);
        }
        self.target(expression, true)
    }

    /// The type the context expects from an expression: a declared type, a parameter, a return type.
    /// `arguments` is off when the caller is itself needed to pick the method the argument goes to.
    pub fn target(&self, expression: Node, arguments: bool) -> Option<Type> {
        if self.spent() {
            return None;
        }
        let mut inner = expression;
        let mut holder = crate::engine::source::parent(expression)?;
        while holder.kind() == "parenthesized_expression" {
            inner = holder;
            holder = crate::engine::source::parent(holder)?;
        }
        match holder.kind() {
            "argument_list" if arguments => {
                let call = crate::engine::source::parent(holder)?;
                let position = call_arguments(call).iter().position(|argument| *argument == inner)?;
                let resolved = self.resolve_any(call)?;
                let method = &resolved.method;
                let last = method.generic_parameters.len().checked_sub(1)?;
                let pattern = match method.generic_parameters.get(position.min(last))? {
                    Type::Array(element) if method.varargs && position >= last => element,
                    other => other,
                };
                let marked = self.busy.borrow_mut().insert(unwrap(inner).id());
                let map = self.call_map(&resolved, call, true);
                if marked {
                    self.busy.borrow_mut().remove(&unwrap(inner).id());
                }
                Some(pattern.substitute(&map))
            }
            "variable_declarator" => {
                let declaration = crate::engine::source::parent(holder)?;
                declaration
                    .field("type")
                    .filter(|kind| !self.inferred_local(self.file.text_of(*kind)))?;
                self.declared_type(declaration, Some(holder))
            }
            "assignment_expression" if holder.field("right") == Some(inner) => self.type_of(holder.field("left")?),
            "cast_expression" if FUNCTIONS.contains(&unwrap(inner).kind()) => self.type_node(holder.field("type")?),
            "resource" => self.type_node(holder.field("type")?),
            "return_statement" => self.returned_type(holder),
            "lambda_expression" if holder.field("body") == Some(inner) => {
                let (_, returned) = self.function_type(&self.target(holder, true)?)?;
                (self.usable(holder, &returned) && returned != Type::Primitive("void")).then_some(returned)
            }
            "ternary_expression" if holder.field("condition") != Some(inner) => self.target(holder, arguments),
            // An arm of a switch expression, `case 1 -> value;` or `yield value;`, is typed like the whole switch.
            "expression_statement" => {
                let rule = crate::engine::source::parent(holder).filter(|rule| rule.kind() == "switch_rule")?;
                let switch = crate::engine::source::parent(crate::engine::source::parent(rule)?)?;
                (switch.kind() == "switch_expression")
                    .then(|| self.target(switch, arguments))
                    .flatten()
            }
            "yield_statement" => self.target(
                crate::engine::source::ancestor(holder, &["switch_expression"])?,
                arguments,
            ),
            "array_initializer" => match self.type_of(holder)? {
                Type::Array(element) => Some(*element),
                _ => None,
            },
            _ => None,
        }
    }

    /// `this(...)` or `super(...)` at the start of a constructor.
    /// One more turn at a call whose arguments may ask for it again; the third turn in a row is refused.
    fn in_turn(&self, call: Node, pick: impl FnOnce() -> Option<Call>) -> Option<Call> {
        let turns = *self.resolving.borrow().get(&call.id()).unwrap_or(&0u8);
        if turns >= 2 {
            self.refuse(Guard::Picked(call.id()));
            return None;
        }
        self.resolving.borrow_mut().insert(call.id(), turns + 1);
        let outer = self.site.replace(Some(call.start_byte()));
        let found = pick();
        self.site.set(outer);
        if turns == 0 {
            self.resolving.borrow_mut().remove(&call.id());
        } else {
            self.resolving.borrow_mut().insert(call.id(), turns);
        }
        found
    }

    pub fn resolve_delegation(&self, call: Node) -> Option<Call> {
        if self.spent() {
            return None;
        }
        self.in_turn(call, || self.pick_delegation(call))
    }

    fn pick_delegation(&self, call: Node) -> Option<Call> {
        let own = enclosing_type(self.file, self.scope, call)?;
        let delegate = call.field("constructor").map(|part| part.kind());
        let owner = if delegate == Some("super") {
            self.type_of_super(&own)?
        } else {
            self.own_type(&own)
        };
        let info = self.index.get(&owner.name())?;
        let candidates: Vec<(&ClassInfo, &Method)> = info
            .methods
            .iter()
            .filter(|method| method.name == "<init>")
            .map(|method| (info, method))
            .collect();
        self.select(owner, &candidates, &self.shapes(call))
    }

    /// The constructor an enum constant calls, with the constant's arguments.
    pub fn resolve_enum_constant(&self, constant: Node) -> Option<Call> {
        let own = enclosing_type(self.file, self.scope, constant)?;
        self.constructor_of(constant, &self.own_type(&own))
    }

    /// The constructor of the superclass that a constructor without `this(...)` or `super(...)` calls.
    pub fn resolve_implicit_super(&self, constructor: Node) -> Option<Call> {
        let own = enclosing_type(self.file, self.scope, constructor)?;
        self.constructor_of(constructor, &self.type_of_super(&own)?)
    }

    fn constructor_of(&self, node: Node, owner: &Type) -> Option<Call> {
        if self.spent() {
            return None;
        }
        self.in_turn(node, || {
            let info = self.index.get(&owner.name())?;
            let candidates: Vec<(&ClassInfo, &Method)> = info
                .methods
                .iter()
                .filter(|method| method.name == "<init>")
                .map(|method| (info, method))
                .collect();
            self.select(owner.clone(), &candidates, &self.shapes(node))
        })
    }

    fn type_of_super(&self, own: &str) -> Option<Type> {
        let own = self.own_type(own);
        let info = self.index.get(&own.name())?;
        let parent = info.superclass.clone().unwrap_or(OBJECT.to_string());
        let given = if self.as_declared {
            self.index.declared_arguments_as(&own, &parent)
        } else {
            self.index.arguments_as(&own, &parent)
        };
        Some(Type::Class(parent.clone(), given.unwrap_or_default()))
    }

    /// The least upper bound of two class types, as far as single inheritance and shared interfaces give it.
    pub fn shared(&self, a: &Type, b: &Type) -> Type {
        let (left, right) = (a.name(), b.name());
        if self.index.is_subtype(&left, &right) {
            return b.clone();
        }
        if self.index.is_subtype(&right, &left) {
            return a.clone();
        }
        let lineage = self.index.lineage(&left);
        let common: Vec<&String> = lineage
            .iter()
            .filter(|ancestor| {
                *ancestor != OBJECT && !ancestor.contains('&') && self.index.is_subtype(&right, ancestor)
            })
            .collect();
        let mut lowest: Vec<&str> = common
            .iter()
            .filter(|one| {
                !common
                    .iter()
                    .any(|other| other != *one && self.index.is_subtype(other, one))
            })
            .map(|one| one.as_str())
            .collect();
        lowest.dedup();
        if lowest.len() > 1 {
            let interface = |name: &str| self.index.get(name).is_some_and(|info| info.is_interface);
            lowest.sort_by(|x, y| {
                interface(x)
                    .cmp(&interface(y))
                    .then(self.rank(y, 0).cmp(&self.rank(x, 0)))
                    .then(x.cmp(y))
            });
            return Type::class(&lowest.join("&"));
        }
        let found = lowest.first().map(ToString::to_string);
        // What two types with type arguments share has type arguments too: it is not a raw type.
        let written = |kind: &Type| matches!(kind, Type::Class(_, given) if !given.is_empty());
        match found.as_deref() {
            Some(found) if written(a) && written(b) => self.index.declared(found),
            found => Type::class(found.unwrap_or(OBJECT)),
        }
    }

    /// The length of the longest chain of supertypes from a class up to `Object`, which orders the parts of an
    /// intersection: the deepest first.
    fn rank(&self, name: &str, depth: usize) -> usize {
        let Some(info) = self.index.get(name).filter(|_| depth < 64 && name != OBJECT) else {
            return 0;
        };
        let above = info
            .superclass
            .iter()
            .chain(&info.interfaces)
            .map(|parent| self.rank(parent, depth + 1))
            .max()
            .unwrap_or(0);
        above + 1
    }

    /// A `var` initialised by a switch expression whose results all have one class type (or `null`) gets that type.
    fn switch_result(&self, expression: Node) -> Option<Type> {
        let mut holder = crate::engine::source::parent(expression)?;
        while holder.kind() == "parenthesized_expression" {
            holder = crate::engine::source::parent(holder)?;
        }
        let declarator = Some(holder).filter(|holder| holder.kind() == "variable_declarator")?;
        let written = crate::engine::source::parent(declarator)?.child_by_field_name("type")?;
        if self.file.text_of(written) != "var" {
            return None;
        }
        self.switch_results(expression)
    }

    fn switch_results(&self, expression: Node) -> Option<Type> {
        let results: Vec<Option<Type>> = switch_values(expression)
            .into_iter()
            .map(|value| {
                let inner = unwrap(value);
                if inner.kind() == "switch_expression" {
                    self.switch_results(inner)
                } else {
                    self.type_of(value)
                }
            })
            .collect();
        let mut classes = results.iter().filter(|result| !matches!(result, Some(Type::Null)));
        let first = classes.next()?.clone()?;
        (matches!(first, Type::Class(..)) && classes.all(|result| result.as_ref() == Some(&first))).then_some(first)
    }

    /// The expression is an argument for a parameter whose type is a type variable of the called method.
    fn fills_type_variable(&self, expression: Node) -> bool {
        let mut inner = expression;
        let mut holder = crate::engine::source::parent(expression);
        while let Some(node) = holder.filter(|node| node.kind() == "parenthesized_expression") {
            inner = node;
            holder = crate::engine::source::parent(node);
        }
        let Some(call) = holder
            .filter(|node| node.kind() == "argument_list")
            .and_then(|list| crate::engine::source::parent(list))
        else {
            return false;
        };
        let Some(position) = call_arguments(call).iter().position(|argument| *argument == inner) else {
            return false;
        };
        let resolved = match call.kind() {
            "method_invocation" => self.resolve_call(call),
            "object_creation_expression" => self.resolve_constructor(call),
            _ => None,
        };
        resolved.is_some_and(|resolved| {
            let method = &resolved.method;
            let last = method.generic_parameters.len().saturating_sub(1);
            match method.generic_parameters.get(position.min(last)) {
                Some(Type::Variable(name)) => method.type_parameters.contains(name),
                _ => false,
            }
        })
    }

    fn initializer(&self, expression: Node) -> Option<Type> {
        let holder = crate::engine::source::parent(expression)?;
        match holder.kind() {
            "array_creation_expression" => self.type_of(holder),
            "variable_declarator" => self.declared_type(crate::engine::source::parent(holder)?, Some(holder)),
            "array_initializer" => match self.type_of(holder)? {
                Type::Array(element) => Some(*element),
                _ => None,
            },
            _ => None,
        }
    }

    /// The type javac infers for a lambda parameter written without one.
    pub fn inferred_parameter(&self, lambda: Node, position: usize) -> Option<Type> {
        self.lambda_parameter(lambda, position)
    }

    fn lambda_parameter(&self, lambda: Node, position: usize) -> Option<Type> {
        if lambda.kind() != "lambda_expression" || self.depth.get() > 40 {
            return None;
        }
        if self.depth.get() == 0 {
            self.work.set(0);
        }
        if let Some(found) = self.solved_parameter(lambda, position) {
            return Some(found);
        }
        self.depth.set(self.depth.get() + 1);
        let kind = self
            .lambda_target(lambda)
            .and_then(|target| self.function_type(&target))
            .and_then(|(parameters, _)| parameters.into_iter().nth(position))
            .filter(|kind| self.usable(lambda, kind));
        self.depth.set(self.depth.get() - 1);
        kind
    }

    pub fn type_of(&self, expression: Node) -> Option<Type> {
        let expression = unwrap(expression);
        if let Some(known) = self.cache.borrow().get(&expression.id()) {
            return known.clone();
        }
        if let Some(known) = self.exact.then(|| self.guarded_answer(expression.id())).flatten() {
            return known;
        }
        if self.depth.get() > 40 {
            return None;
        }
        if self.depth.get() == 0 {
            self.work.set(0);
        }
        if self.work.get() > WORK_LIMIT {
            return None;
        }
        self.step();
        self.depth.set(self.depth.get() + 1);
        let before = self.skipped.get();
        let mark = self.mark_refusals();
        self.type_long_chain(expression);
        let kind = self.compute_type(expression);
        self.depth.set(self.depth.get() - 1);
        if self.work.get() > WORK_LIMIT {
            if self.depth.get() == 0 {
                GIVEN_UP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if crate::engine::settings::debugging("resolver") {
                    eprintln!("gave up: {}:{}", self.file.path, expression.start_position().row + 1);
                }
                // The same question would use up the same work again: the answer stays unknown.
                self.cache.borrow_mut().insert(expression.id(), None);
            }
            return None;
        }
        if self.skipped.get() == before || (!self.exact && self.busy.borrow().is_empty()) {
            self.cache.borrow_mut().insert(expression.id(), kind.clone());
        } else if self.exact {
            self.keep_guarded(expression.id(), mark, kind.as_ref());
        }
        kind
    }

    /// PMD's typeIs: the static type is the named type or a subtype of it.
    pub fn type_is(&self, expression: Node, name: &str) -> bool {
        match self.type_of(expression) {
            Some(Type::Class(actual, _)) => self.index.is_subtype(&actual, name),
            Some(Type::Array(_))
                if matches!(
                    name,
                    "java.lang.Object" | "java.lang.Cloneable" | "java.io.Serializable"
                ) =>
            {
                true
            }
            Some(other) => other.name() == name,
            None => false,
        }
    }

    /// PMD's matchesSig for `Owner#name(param,...)`, with `_` for any type and `_*` for any parameters.
    pub fn matches_sig(&self, call: Node, signature: &str) -> bool {
        let Some((owner, rest)) = signature.split_once('#') else {
            return false;
        };
        let Some((name, parameters)) = rest.trim_end_matches(')').split_once('(') else {
            return false;
        };
        if call.field("name").is_none_or(|node| self.file.text_of(node) != name) {
            return false;
        }
        let Some(resolved) = self.resolve_call(call) else {
            return false;
        };
        let receiver = match call.field("object").filter(|object| object.kind() != "super") {
            Some(_) => resolved.receiver.name(),
            None => resolved.declaring,
        };
        if owner != "_" && !self.index.is_subtype(&receiver, owner) {
            return false;
        }
        if parameters == "_*" {
            return true;
        }
        let wanted: Vec<&str> = if parameters.is_empty() {
            Vec::new()
        } else {
            parameters.split(',').map(str::trim).collect()
        };
        let method = resolved.method;
        wanted.len() == method.parameters.len()
            && wanted
                .iter()
                .zip(&method.parameters)
                .all(|(want, formal)| *want == "_" || formal.name() == *want)
    }
}
