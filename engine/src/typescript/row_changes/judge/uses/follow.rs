//! Following one use of a row to where it ends.
use super::{OVER, Walk};
use crate::typescript::row_changes::judge::Judge;
use crate::typescript::row_changes::models::classes::decorator;
use crate::typescript::row_changes::values::syntax::{argument, bare, key, string};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, CallExpression, Expression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

const SENDING: [&str; 3] = ["json", "send", "jsonp"];
const ANSWERS: [&str; 5] = ["res", "response", "reply", "NextResponse", "Response"];
const ROUTES: [&str; 6] = ["Get", "Post", "Put", "Patch", "Delete", "All"];
const COPYING: [&str; 2] = ["toObject", "toJSON"];
/// What these give is the row again, or a promise of it, and so is what they hand a callback.
const GIVING: [&str; 7] = ["save", "reload", "populate", "set", "$set", "then", "depopulate"];
const PASSING: [&str; 6] = ["filter", "sort", "toSorted", "slice", "find", "at"];

fn is_answer(callee: &Expression) -> bool {
    let Expression::StaticMemberExpression(member) = callee else {
        return false;
    };
    if !SENDING.contains(&member.property.name.as_str()) {
        return false;
    }
    let mut object = bare(&member.object);
    loop {
        match object {
            Expression::Identifier(name) => return ANSWERS.contains(&name.name.as_str()),
            Expression::CallExpression(call) => match bare(&call.callee) {
                Expression::StaticMemberExpression(member) => object = bare(&member.object),
                _ => return false,
            },
            _ => return false,
        }
    }
}

fn is_global(callee: &Expression, object: &str, method: &str) -> bool {
    matches!(callee, Expression::StaticMemberExpression(member) if member.property.name == method
        && matches!(&member.object, Expression::Identifier(name) if name.name == object))
}

fn calls_one_of(callee: &Expression, methods: &[&str]) -> bool {
    matches!(callee, Expression::StaticMemberExpression(member) if methods.contains(&member.property.name.as_str()))
}

/// `this.name`, by which a class calls its own method.
fn is_own_call(kind: AstKind, name: &str) -> bool {
    matches!(kind, AstKind::StaticMemberExpression(member) if member.property.name == name
        && matches!(member.object, Expression::ThisExpression(_)))
}

impl<'a> Judge<'_, '_, 'a> {
    /// Whether this use of the row, and of what it becomes, leaves the value unread.
    pub(super) fn follow(&mut self, walk: &mut Walk, from: NodeId) -> bool {
        let found = &self.flow.project.files[walk.file];
        let nodes = &found.nodes;
        if walk.write.contains_inclusive(found.kind(from).span()) {
            return true;
        }
        let mut current = from;
        for _ in 0..64 {
            let span = found.kind(current).span();
            let (parent, kind) = nodes.above(current);
            match kind {
                AstKind::StaticMemberExpression(member) => {
                    let name = member.property.name.as_str();
                    let (_, above) = nodes.above(parent);
                    let written = match above {
                        AstKind::AssignmentExpression(assignment) => assignment.left.span() == member.span,
                        AstKind::UnaryExpression(unary) => unary.operator.is_delete(),
                        _ => false,
                    };
                    if name == walk.field && !written {
                        return false;
                    }
                    let AstKind::CallExpression(call) = above else {
                        return true;
                    };
                    if call.callee.span() != member.span {
                        return true;
                    }
                    if COPYING.contains(&name) {
                        walk.seen.used = true;
                        return true;
                    }
                    if matches!(name, "get" | "getDataValue") {
                        return argument(&call.arguments, 0)
                            .and_then(string)
                            .is_some_and(|got| got != walk.field);
                    }
                    if name == "save" {
                        walk.seen.used = true;
                        walk.seen.saved = true;
                    }
                    if GIVING.contains(&name) {
                        self.items(walk, call);
                        return self.follow_call(walk, call);
                    }
                    if OVER.contains(&name) {
                        self.items(walk, call);
                    }
                    let returns_row = matches!(name, "map" | "flatMap") && self.returns_holder(walk, call);
                    if PASSING.contains(&name) || returns_row {
                        return self.follow_call(walk, call);
                    }
                    return true;
                }
                AstKind::ComputedMemberExpression(member) => {
                    if member.object.span() != span {
                        return true;
                    }
                    match bare(&member.expression) {
                        Expression::NumericLiteral(_) => current = parent,
                        Expression::StringLiteral(name) => {
                            let written = matches!(nodes.above(parent).1, AstKind::AssignmentExpression(assignment)
                                if assignment.left.span() == member.span);
                            return written || name.value.as_str() != Some(walk.field);
                        }
                        _ => return false,
                    }
                }
                AstKind::CallExpression(call) => {
                    if call.callee.span() == span {
                        return true;
                    }
                    if is_answer(&call.callee) || is_global(&call.callee, "JSON", "stringify") {
                        walk.seen.used = true;
                        return true;
                    }
                    if is_global(&call.callee, "Promise", "all") {
                        current = parent;
                    } else {
                        return is_global(&call.callee, "Reflect", "deleteProperty")
                            || is_global(&call.callee, "Object", "assign")
                                && call.arguments.first().is_some_and(|first| first.span() == span);
                    }
                }
                AstKind::ObjectProperty(_) | AstKind::ObjectExpression(_) | AstKind::ArrayExpression(_) => {
                    current = parent;
                }
                AstKind::LogicalExpression(_) | AstKind::AwaitExpression(_) => current = parent,
                AstKind::ConditionalExpression(choice) => {
                    if choice.test.span() == span {
                        return true;
                    }
                    current = parent;
                }
                AstKind::SpreadElement(_) => {
                    if matches!(nodes.above(parent).1, AstKind::ObjectExpression(_)) {
                        return false;
                    }
                    current = parent;
                }
                AstKind::ReturnStatement(_) => return self.returned_from(walk, parent),
                AstKind::ArrowFunctionExpression(found) if found.get_expression().is_some() => {
                    return self.returned_from(walk, parent);
                }
                AstKind::ExpressionStatement(_) => return true,
                AstKind::VariableDeclarator(declarator) => return self.declared(walk, &declarator.id),
                AstKind::AssignmentExpression(assignment) => {
                    if assignment.left.span() == span {
                        return true;
                    }
                    let AssignmentTarget::AssignmentTargetIdentifier(name) = &assignment.left else {
                        return false;
                    };
                    walk.hold(nodes.symbol(name));
                    return true;
                }
                AstKind::ForOfStatement(each) => {
                    if let oxc_ast::ast::ForStatementLeft::VariableDeclaration(variables) = &each.left {
                        for declarator in &variables.declarations {
                            walk.hold(declarator.id.get_binding_identifier().and_then(|id| id.symbol_id.get()));
                        }
                    }
                    return true;
                }
                AstKind::IfStatement(_)
                | AstKind::UnaryExpression(_)
                | AstKind::BinaryExpression(_)
                | AstKind::WhileStatement(_)
                | AstKind::TemplateLiteral(_) => return true,
                _ => return false,
            }
        }
        false
    }

    fn follow_call(&mut self, walk: &mut Walk, call: &'a CallExpression<'a>) -> bool {
        let id = self.flow.project.files[walk.file].id(call.span);
        id.is_some_and(|id| self.follow(walk, id))
    }

    fn declared(&mut self, walk: &mut Walk, pattern: &'a BindingPattern<'a>) -> bool {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                walk.hold(id.symbol_id.get());
                true
            }
            BindingPattern::ObjectPattern(object) => {
                object.rest.is_none()
                    && object
                        .properties
                        .iter()
                        .all(|property| key(&property.key).is_some_and(|name| name != walk.field))
            }
            BindingPattern::ArrayPattern(array) => {
                for element in array.elements.iter().flatten() {
                    walk.hold(element.get_binding_identifier().and_then(|id| id.symbol_id.get()));
                }
                true
            }
            BindingPattern::AssignmentPattern(_) => false,
        }
    }

    /// The parameters of a callback over a list hold its items.
    fn items(&mut self, walk: &mut Walk, call: &'a CallExpression<'a>) {
        let Some(first) = argument(&call.arguments, 0) else {
            return;
        };
        let parameters = match bare(first) {
            Expression::ArrowFunctionExpression(function) => &function.params,
            Expression::FunctionExpression(function) => &function.params,
            _ => return,
        };
        let two = calls_one_of(&call.callee, &["sort", "toSorted", "save"]);
        for parameter in parameters.items.iter().take(if two { 2 } else { 1 }) {
            match &parameter.pattern {
                BindingPattern::BindingIdentifier(id) => walk.hold(id.symbol_id.get()),
                pattern => {
                    if !self.declared(walk, pattern) {
                        walk.holders.clear();
                    }
                }
            }
        }
    }

    fn returns_holder(&self, walk: &Walk, call: &'a CallExpression<'a>) -> bool {
        let Some(first) = argument(&call.arguments, 0) else {
            return false;
        };
        let nodes = &self.flow.project.files[walk.file].nodes;
        let region: Span = first.span();
        nodes.within(region).any(|(_, kind)| match kind {
            AstKind::IdentifierReference(name) => nodes.symbol(name).is_some_and(|symbol| walk.known.contains(&symbol)),
            _ => false,
        })
    }

    /// A row that a function returns is used when that function answers a request by itself.
    fn returned_from(&mut self, walk: &mut Walk, from: NodeId) -> bool {
        let found = &self.flow.project.files[walk.file];
        let nodes = &found.nodes;
        let function = match found.kind(from) {
            AstKind::ArrowFunctionExpression(_) => Some(from),
            _ => nodes.function(from),
        };
        let Some(function) = function else { return false };
        let (parent, above) = nodes.above(function);
        match above {
            AstKind::CallExpression(call) => {
                let mapping = calls_one_of(&call.callee, &["map", "flatMap"]);
                mapping && self.follow(walk, parent)
            }
            AstKind::MethodDefinition(method) => {
                let class = nodes.semantic.nodes().parent_node(nodes.above(parent).0);
                let AstKind::Class(class) = class.kind() else {
                    return false;
                };
                let names: Vec<&str> = decorator(&class.decorators).map(|(name, _)| name).collect();
                let own: Vec<&str> = decorator(&method.decorators).map(|(name, _)| name).collect();
                let reads = |name: &&str| matches!(*name, "Render" | "UseInterceptors" | "Resolver");
                let answers = names.contains(&"Controller")
                    && own.iter().any(|name| ROUTES.contains(name))
                    && !names.iter().chain(&own).any(reads)
                    && !self.reading.intercepted
                    && !key(&method.key).is_some_and(|name| {
                        let region = class.span;
                        nodes.within(region).any(|(_, kind)| is_own_call(kind, name))
                    });
                walk.seen.used |= answers;
                answers
            }
            _ => false,
        }
    }
}
