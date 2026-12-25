//! What a reference stands for on the compiler's trees: the functions and classes a name resolves to through
//! aliases and `const` copies, how an expression refers to them (a call, a passed reference, a getter access), and
//! the parts of a function that run when it is called.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Symbol;
use crate::typescript::types::tables::kind as k;
use std::rc::Rc;

const ALIAS_DEPTH: usize = 5;
pub const FUNCTION_METHODS: [&str; 3] = ["call", "apply", "bind"];

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Call,
    Reference,
    Access,
}

pub fn includes(list: &[At], node: &At) -> bool {
    list.iter().any(|each| each.same(node))
}

/// `depthFirst` over `syntaxChildren`: the node and everything under it, parents first.
pub fn depth_first(root: &At) -> Vec<At> {
    let mut found = Vec::new();
    let mut pending = vec![root.clone()];
    while let Some(node) = pending.pop() {
        pending.extend(node.children().into_iter().rev());
        found.push(node);
    }
    found
}

fn inner_of(expression: &At) -> Option<At> {
    match expression.kind() {
        k::PARENTHESIZED_EXPRESSION
        | k::AS_EXPRESSION
        | k::SATISFIES_EXPRESSION
        | k::NON_NULL_EXPRESSION
        | k::TYPE_ASSERTION_EXPRESSION => expression.child("expression"),
        k::BINARY_EXPRESSION
            if expression
                .child("operatorToken")
                .is_some_and(|operator| operator.is(k::COMMA_TOKEN)) =>
        {
            expression.child("right")
        }
        _ => None,
    }
}

/// `unwrapExpression`: under parentheses, type assertions, `!` and the left sides of comma expressions.
pub fn unwrap_expression(expression: &At) -> At {
    let mut current = expression.clone();
    while let Some(inner) = inner_of(&current) {
        current = inner;
    }
    current
}

pub fn is_wrapper(node: &At) -> bool {
    inner_of(node).is_some()
}

fn is_function_literal(node: &At) -> bool {
    matches!(
        node.kind(),
        k::ARROW_FUNCTION | k::FUNCTION_EXPRESSION | k::CLASS_EXPRESSION
    )
}

/// `functionLiteralOf`: the expression when it is a function or class literal, or the first one among the
/// arguments of the calls it is wrapped in.
pub fn function_literal_of(expression: &At) -> Option<At> {
    let mut pending = vec![expression.clone()];
    let mut next = 0;
    while next < pending.len() {
        let inner = unwrap_expression(&pending[next]);
        next += 1;
        if is_function_literal(&inner) {
            return Some(inner);
        }
        if inner.is(k::CALL_EXPRESSION) {
            pending.extend(inner.listed("arguments"));
        }
    }
    None
}

fn function_of(declaration: &At) -> Option<At> {
    match declaration.kind() {
        k::FUNCTION_DECLARATION | k::METHOD_DECLARATION | k::GET_ACCESSOR => {
            declaration.child("body").map(|_| declaration.clone())
        }
        k::CLASS_DECLARATION => Some(declaration.clone()),
        k::VARIABLE_DECLARATION | k::PROPERTY_ASSIGNMENT | k::PROPERTY_DECLARATION => {
            function_literal_of(&declaration.child("initializer")?)
        }
        k::EXPORT_ASSIGNMENT => function_literal_of(&declaration.child("expression")?),
        _ => None,
    }
}

pub fn is_reference_expression(node: &At) -> bool {
    node.is(k::IDENTIFIER) || node.is(k::PROPERTY_ACCESS_EXPRESSION)
}

/// `nameOf`: the identifier, or the member name of a property access.
pub fn name_of(node: &At) -> Option<At> {
    if node.is(k::IDENTIFIER) {
        Some(node.clone())
    } else {
        node.child("name")
    }
}

pub fn is_call_like(node: &At) -> bool {
    node.is(k::CALL_EXPRESSION) || node.is(k::NEW_EXPRESSION)
}

fn is_callee_of(parent: &At, node: &At) -> bool {
    is_call_like(parent) && parent.child("expression").is_some_and(|callee| callee.same(node))
}

fn is_callback_position(node: &At) -> bool {
    let Some(parent) = node.parent() else { return false };
    if is_call_like(&parent) {
        return includes(&parent.listed("arguments"), node);
    }
    parent.is(k::PROPERTY_ACCESS_EXPRESSION)
        && parent.child("expression").is_some_and(|object| object.same(node))
        && parent
            .child("name")
            .and_then(|name| name.text())
            .is_some_and(|name| FUNCTION_METHODS.contains(&name.as_str()))
}

/// `referenceOf`: the name an expression calls, passes on or reads through a getter.
pub fn reference_of(node: &At) -> Option<(At, Mode)> {
    if is_call_like(node) {
        let target = unwrap_expression(&node.child("expression")?);
        return is_reference_expression(&target).then_some((target, Mode::Call));
    }
    if !is_reference_expression(node) {
        return None;
    }
    if is_callback_position(node) {
        return Some((node.clone(), Mode::Reference));
    }
    let callee = node.parent().is_some_and(|parent| is_callee_of(&parent, node));
    (node.is(k::PROPERTY_ACCESS_EXPRESSION) && !callee).then(|| (node.clone(), Mode::Access))
}

pub fn reference_name(target: &At) -> String {
    name_of(target).and_then(|name| name.text()).unwrap_or_default()
}

pub fn symbol_of(types: &mut Types, node: &At) -> Option<Rc<Symbol>> {
    types.symbol_at_handle(&node.handle())
}

/// `aliasedSymbolAt`.
pub fn aliased_symbol_at(types: &mut Types, node: &At) -> Option<Rc<Symbol>> {
    let symbol = symbol_of(types, node);
    types.unaliased(symbol)
}

fn declarations_of(types: &mut Types, symbol: Option<Rc<Symbol>>) -> Vec<At> {
    let resolved = types.unaliased(symbol);
    let handles = resolved.map(|symbol| symbol.declarations.clone()).unwrap_or_default();
    handles.iter().filter_map(|handle| At::of(types, handle)).collect()
}

fn aliased_symbol_of(types: &mut Types, declaration: &At) -> Option<Rc<Symbol>> {
    let initializer = declaration
        .child("initializer")
        .filter(|_| declaration.is(k::VARIABLE_DECLARATION))
        .map(|initializer| unwrap_expression(&initializer))?;
    let name = name_of(&initializer).filter(|_| is_reference_expression(&initializer))?;
    symbol_of(types, &name)
}

fn aliased_declarations(types: &mut Types, symbol: Option<Rc<Symbol>>) -> Vec<At> {
    let mut found = Vec::new();
    let mut pending = vec![(symbol, ALIAS_DEPTH)];
    let mut next = 0;
    while next < pending.len() {
        let (current, depth) = pending[next].clone();
        next += 1;
        let declarations = declarations_of(types, current);
        if depth > 0 {
            for declaration in &declarations {
                if let Some(alias) = aliased_symbol_of(types, declaration) {
                    pending.push((Some(alias), depth - 1));
                }
            }
        }
        found.extend(declarations);
    }
    found
}

/// `functionsOfSymbol`: the functions and classes a symbol stands for; an access counts getters only.
pub fn functions_of_symbol(types: &mut Types, symbol: Option<Rc<Symbol>>, mode: Mode) -> Vec<At> {
    let declarations = aliased_declarations(types, symbol);
    declarations
        .iter()
        .filter(|declaration| mode != Mode::Access || declaration.is(k::GET_ACCESSOR))
        .filter_map(function_of)
        .collect()
}

/// `functionsOf`.
pub fn functions_of(types: &mut Types, target: &At, mode: Mode) -> Vec<At> {
    let symbol = name_of(target).and_then(|name| symbol_of(types, &name));
    functions_of_symbol(types, symbol, mode)
}

fn constructor_parts(class: &At) -> Vec<At> {
    let mut parts = Vec::new();
    for member in class.listed("members") {
        if member.is(k::CONSTRUCTOR) {
            parts.extend(member.listed("parameters"));
            parts.extend(member.child("body"));
            continue;
        }
        let initializer = member.child("initializer").filter(|_| {
            member.is(k::PROPERTY_DECLARATION) && !member.table.has_modifier(member.index, k::STATIC_KEYWORD)
        });
        parts.extend(initializer.filter(|initializer| function_literal_of(initializer).is_none()));
    }
    parts
}

pub fn is_class(node: &At) -> bool {
    node.is(k::CLASS_DECLARATION) || node.is(k::CLASS_EXPRESSION)
}

/// `bodyParts`: what runs when the function is called, or the class is constructed.
pub fn body_parts(function: &At) -> Vec<At> {
    if is_class(function) {
        return constructor_parts(function);
    }
    function
        .listed("parameters")
        .into_iter()
        .chain(function.child("body"))
        .collect()
}
