//! What a name stands for: a variable, a parameter or something imported from another file.
use super::{Asked, Flow, library};
use crate::typescript::row_changes::project::Exported;
use crate::typescript::row_changes::values::{Value, syntax};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, BindingPattern};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;

impl<'a> Flow<'_, 'a> {
    pub fn name(&mut self, file: usize, symbol: SymbolId) -> Value {
        self.remembered(Asked::Name(file, symbol), |flow| flow.declared(file, symbol))
    }

    pub(super) fn declared(&mut self, file: usize, symbol: SymbolId) -> Value {
        let project = self.project;
        let nodes = &project.files[file].nodes;
        let scoping = nodes.semantic.scoping();
        let declaration = scoping.symbol_declaration(symbol);
        let span = scoping.symbol_span(symbol);
        let value = match nodes.semantic.nodes().kind(declaration) {
            AstKind::VariableDeclarator(declarator) => self.variable(file, declarator, symbol),
            AstKind::FormalParameter(parameter) => {
                let value = self.parameter(file, declaration, &parameter.pattern, span);
                value.join(self.assigned(file, symbol))
            }
            AstKind::FormalParameterRest(_) | AstKind::CatchParameter(_) => Value::Unknown,
            AstKind::Function(function) => Value::Function((file, function.node_id.get())),
            AstKind::Class(class) => Value::Class((file, class.node_id.get())),
            AstKind::ImportSpecifier(specifier) => {
                let name = specifier.imported.name();
                self.import(file, declaration, Some(&name))
            }
            AstKind::ImportDefaultSpecifier(_) => self.import(file, declaration, Some("default")),
            AstKind::ImportNamespaceSpecifier(_) => self.import(file, declaration, None),
            _ => Value::Unknown,
        };
        self.queried(file, symbol, value)
    }

    pub(super) fn import(&mut self, file: usize, specifier: oxc_semantic::NodeId, name: Option<&str>) -> Value {
        let project = self.project;
        let nodes = project.files[file].nodes.semantic.nodes();
        let AstKind::ImportDeclaration(import) = nodes.parent_node(specifier).kind() else {
            return Value::Unknown;
        };
        let source = import.source.value.as_str().unwrap_or_default();
        self.from(file, source, name)
    }

    /// What `name` of the module `source` stands for, or the whole module.
    pub fn from(&mut self, file: usize, source: &str, name: Option<&str>) -> Value {
        if let Some(library) = library(source) {
            let name = name.filter(|name| *name != "default").unwrap_or("*");
            return Value::Imported(library, name.into());
        }
        let Some(target) = self.project.imported(file, source) else {
            return Value::Unknown;
        };
        match name {
            Some(name) => self.export(target, name, 0),
            None if self.project.files[target].whole => self.export(target, "default", 0),
            None => Value::Module(target),
        }
    }

    pub fn export(&mut self, file: usize, name: &str, depth: usize) -> Value {
        if depth > 8 {
            return Value::Unknown;
        }
        let project = self.project;
        let found = &project.files[file];
        match found.exported(name) {
            Some(Exported::Value(value)) => self.eval(file, value),
            Some(Exported::Name(local)) => match found.root_symbol(local) {
                Some(symbol) => self.name(file, symbol),
                None => Value::Unknown,
            },
            Some(Exported::Declared(id)) => match found.kind(id) {
                AstKind::Function(function) => Value::Function((file, function.node_id.get())),
                AstKind::Class(class) => Value::Class((file, class.node_id.get())),
                _ => Value::Unknown,
            },
            Some(Exported::From(source, imported)) => self.from(file, source, imported),
            // A CommonJS module without `module.exports` is its own default.
            None if name == "default" => Value::Module(file),
            None => {
                if let Some(value) = found.exported("default") {
                    let whole = match value {
                        Exported::Value(value) => self.eval(file, value),
                        _ => Value::Unknown,
                    };
                    let member = self.member(whole, name);
                    if member != Value::Unknown {
                        return member;
                    }
                }
                for source in found.stars() {
                    let value = self.from(file, source, Some(name));
                    if value != Value::Unknown {
                        return value;
                    }
                }
                Value::Unknown
            }
        }
    }

    pub(super) fn variable(
        &mut self,
        file: usize,
        declarator: &'a oxc_ast::ast::VariableDeclarator<'a>,
        symbol: SymbolId,
    ) -> Value {
        let project = self.project;
        let nodes = &project.files[file].nodes;
        let parent = nodes.semantic.nodes().parent_node(declarator.node_id.get());
        let outer = nodes.semantic.nodes().parent_node(parent.id());
        let initial = match (outer.kind(), &declarator.init) {
            (AstKind::ForOfStatement(each), _) => self.eval(file, &each.right).element(),
            (AstKind::ForInStatement(_), _) => Value::Unknown,
            (_, Some(init)) => self.eval(file, init),
            (_, None) => Value::Nothing,
        };
        let span = nodes.semantic.scoping().symbol_span(symbol);
        let initial = self.part(initial, &declarator.id, span);
        initial.join(self.assigned(file, symbol))
    }

    /// What the name at `span` gets when `value` is taken apart by `pattern`.
    pub fn part(&mut self, value: Value, pattern: &'a BindingPattern<'a>, span: oxc_span::Span) -> Value {
        match pattern {
            BindingPattern::BindingIdentifier(_) => value,
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    if property.value.span().contains_inclusive(span) {
                        let Some(name) = syntax::key(&property.key) else {
                            return Value::Unknown;
                        };
                        let value = self.member(value.awaited(), name);
                        return self.part(value, &property.value, span);
                    }
                }
                Value::Unknown
            }
            BindingPattern::ArrayPattern(array) => {
                for (index, element) in array.elements.iter().enumerate() {
                    if let Some(element) = element
                        && element.span().contains_inclusive(span)
                    {
                        let value = value.item(index);
                        return self.part(value, element, span);
                    }
                }
                Value::Unknown
            }
            BindingPattern::AssignmentPattern(default) => self.part(value, &default.left, span),
        }
    }

    /// Everything a name is set to after its declaration.
    pub(super) fn assigned(&mut self, file: usize, symbol: SymbolId) -> Value {
        let project = self.project;
        let nodes = &project.files[file].nodes;
        let mut value = Value::Nothing;
        for use_at in nodes.uses(symbol).collect::<Vec<_>>() {
            let parent = nodes.semantic.nodes().parent_node(use_at);
            let AstKind::AssignmentExpression(assignment) = parent.kind() else {
                continue;
            };
            let span = nodes.semantic.nodes().kind(use_at).span();
            if !matches!(&assignment.left, AssignmentTarget::AssignmentTargetIdentifier(left) if left.span == span) {
                if assignment.left.span().contains_inclusive(span)
                    && assignment.left.as_simple_assignment_target().is_none()
                {
                    return Value::Unknown;
                }
                continue;
            }
            value = value.join(self.eval(file, &assignment.right));
        }
        value
    }
}
