use super::{Call, Function, Module};
use crate::typescript::support::nodes::Nodes;
use crate::typescript::{ParsedFile, resolve::with_side_parsed};
use oxc_ast::AstKind;
use oxc_ast::ast::{ArrowFunctionBody, AssignmentTarget, BindingPattern, Expression, FormalParameters};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use regex::Regex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

static CHANGES_REQUESTS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"baseURL|adapter|\.(?:url|method)\s*=[^=]|\b(?:url|method)\s*:").expect("pattern"));

pub(super) struct Lowering<'b> {
    pub nodes: Nodes<'b>,
    pub bound: HashMap<SymbolId, usize>,
    pub functions: HashMap<NodeId, usize>,
    pub module: Module,
}

pub fn lower(path: &Path) -> Option<Module> {
    let text = crate::engine::source::read_text(path)?;
    let name = path.to_string_lossy().into_owned();
    with_side_parsed(&name, &text, |parsed| read(parsed, path))
}

fn read(parsed: &ParsedFile, path: &Path) -> Module {
    let module = Module {
        path: path.to_path_buf(),
        ..Module::default()
    };
    let nodes = Nodes::of(parsed.program);
    let mut lowering = Lowering {
        nodes,
        bound: HashMap::new(),
        functions: HashMap::new(),
        module,
    };
    let everything: Vec<(NodeId, AstKind)> = lowering.nodes.within(parsed.program.span).collect();
    for (id, kind) in &everything {
        if matches!(kind, AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)) {
            lowering.functions.insert(*id, lowering.module.functions.len());
            lowering.module.functions.push(Function::default());
        }
    }
    for (id, kind) in &everything {
        lowering.node(*id, *kind, parsed);
    }
    lowering.exports(parsed.program);
    lowering.module
}

impl<'b> Lowering<'b> {
    fn node(&mut self, id: NodeId, kind: AstKind<'b>, parsed: &ParsedFile) {
        match kind {
            AstKind::Function(function) => {
                let returns = Vec::new();
                self.function(id, &function.params, function.span, returns);
            }
            AstKind::ArrowFunctionExpression(arrow) => {
                let returns = match &arrow.body {
                    ArrowFunctionBody::FunctionBody(_) => Vec::new(),
                    body => body
                        .as_expression()
                        .map(|value| self.expression(value))
                        .into_iter()
                        .collect(),
                };
                self.function(id, &arrow.params, arrow.span, returns);
            }
            AstKind::ReturnStatement(statement) => {
                let within = self.within(id);
                let value = statement.argument.as_ref().map(|value| self.expression(value));
                if let (Some(function), Some(value)) = (within.first(), value) {
                    self.module.functions[*function].returns.push(value);
                }
            }
            AstKind::CallExpression(call) => {
                let callee = self.expression(&call.callee);
                let args = self.arguments(&call.arguments);
                self.call(id, callee, args, call.span, false, parsed);
                if let Expression::StaticMemberExpression(member) = &call.callee
                    && matches!(member.property.name.as_str(), "push" | "unshift" | "splice")
                {
                    self.changed(&member.object);
                }
            }
            AstKind::ExpressionStatement(statement) => self.handed_over(&statement.expression),
            AstKind::NewExpression(new) => {
                let callee = self.expression(&new.callee);
                let args = self.arguments(&new.arguments);
                self.call(id, callee, args, new.span, true, parsed);
            }
            AstKind::AssignmentExpression(assignment) => {
                let value = self.expression(&assignment.right);
                self.write(&assignment.left, value);
            }
            AstKind::ImportDeclaration(import) if !import.import_kind.is_type() => {
                self.module
                    .imports
                    .extend(import.source.value.as_str().map(String::from));
            }
            AstKind::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                self.module
                    .imports
                    .extend(export.source.value.as_str().map(String::from));
            }
            AstKind::ExportAllDeclaration(export) if !export.export_kind.is_type() => {
                self.module
                    .imports
                    .extend(export.source.value.as_str().map(String::from));
            }
            AstKind::ImportExpression(import) => {
                if let Expression::StringLiteral(source) = &import.source {
                    self.module.imports.extend(source.value.as_str().map(String::from));
                }
            }
            AstKind::StringLiteral(literal) => {
                self.module.strings.extend(literal.value.as_str().map(String::from));
            }
            _ => {}
        }
    }

    fn function(&mut self, id: NodeId, params: &'b FormalParameters<'b>, span: Span, returns: Vec<super::Expr>) {
        let index = self.functions[&id];
        let params: Vec<(String, Option<super::Expr>)> = params
            .items
            .iter()
            .map(|param| {
                let name = match &param.pattern {
                    BindingPattern::BindingIdentifier(name) => name.name.to_string(),
                    _ => String::new(),
                };
                (name, param.initializer.as_ref().map(|value| self.expression(value)))
            })
            .collect();
        let function = &mut self.module.functions[index];
        function.params = params;
        function.returns.extend(returns);
        function.changes_requests = CHANGES_REQUESTS.is_match(self.nodes.text(span));
    }

    pub(super) fn within(&self, id: NodeId) -> Vec<usize> {
        let above = self.nodes.semantic.nodes().ancestor_ids(id);
        above.filter_map(|above| self.functions.get(&above).copied()).collect()
    }

    fn call(
        &mut self,
        id: NodeId,
        callee: super::Expr,
        args: Vec<super::Expr>,
        span: Span,
        is_new: bool,
        parsed: &ParsedFile,
    ) {
        if let (super::Expr::Global(name), Some(super::Expr::Str(source))) = (&callee, args.first())
            && name == "require"
        {
            self.module.imports.push(source.clone());
        }
        let column = parsed.lines.column_utf16(parsed.text, span.start) as usize + 1;
        let place = (parsed.lines.line(span.start) as usize, column);
        let within = self.within(id);
        self.module.calls.push(Call {
            callee,
            args,
            is_new,
            within,
            place,
        });
    }

    fn changed(&mut self, object: &'b Expression<'b>) {
        let mut object = object.get_inner_expression();
        while let Some(member) = object.as_member_expression() {
            object = member.object().get_inner_expression();
        }
        if let Expression::Identifier(name) = object
            && let Some(symbol) = self.nodes.symbol(name)
            && !self.nodes.semantic.scoping().symbol_flags(symbol).is_import()
        {
            let index = self.binding(symbol);
            self.module.bindings[index].is_changed = true;
        }
    }

    fn handed_over(&mut self, statement: &'b Expression<'b>) {
        let Expression::CallExpression(call) = statement.get_inner_expression() else {
            return;
        };
        if matches!(&call.callee, Expression::Identifier(name) if name.name == "fetch") {
            return;
        }
        let first = call.arguments.first().and_then(|first| first.as_expression());
        let Some(Expression::Identifier(name)) = first.map(|first| first.get_inner_expression()) else {
            return;
        };
        let Some(symbol) = self.nodes.symbol(name) else { return };
        if self.nodes.semantic.scoping().symbol_flags(symbol).is_import() {
            return;
        }
        let index = self.binding(symbol);
        if matches!(self.module.bindings[index].value, super::Expr::Object(_)) {
            self.module.bindings[index].is_changed = true;
        }
    }

    fn write(&mut self, target: &'b AssignmentTarget<'b>, value: super::Expr) {
        match target {
            AssignmentTarget::StaticMemberExpression(member) => {
                let object = self.expression(&member.object);
                self.module
                    .writes
                    .push((object, member.property.name.to_string(), value));
                self.changed(&member.object);
            }
            AssignmentTarget::ComputedMemberExpression(member) => self.changed(&member.object),
            AssignmentTarget::AssignmentTargetIdentifier(name) if self.nodes.symbol(name).is_none() => {
                let global = super::Expr::Global("globalThis".to_string());
                self.module.writes.push((global, name.name.to_string(), value));
            }
            _ => {}
        }
    }

    pub(super) fn text(&self, expression: &Expression) -> &'b str {
        self.nodes.text(expression.span())
    }
}
