//! What a function written in place takes from where it is written: its parameter list, or a level of nesting.
use super::shape::{Callable, Shape, is_method_property, is_wrapper};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, FormalParameters, FunctionType, ImportDeclaration, ImportDeclarationSpecifier, TSType, TSTypeName,
};
use oxc_span::GetSpan;
use std::collections::HashSet;

const ERROR_HANDLER_PARAMETERS: u32 = 4;
const LIST_REDUCERS: [&str; 2] = ["reduce", "reduceRight"];
const LIST_CALLS: [&str; 12] = [
    "forEach",
    "map",
    "flatMap",
    "filter",
    "some",
    "every",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "reduce",
    "reduceRight",
];

#[derive(Default)]
struct Names<'a> {
    local_types: HashSet<&'a str>,
    next_functions: HashSet<&'a str>,
    express_namespaces: HashSet<&'a str>,
}

pub struct Signatures<'a> {
    names: Names<'a>,
    typed: bool,
}

fn declarations<'a>(shape: &Shape<'_, 'a>) -> Names<'a> {
    let mut names = Names::default();
    for node in &shape.tree.nodes {
        match node.kind {
            AstKind::TSTypeAliasDeclaration(alias) => {
                names.local_types.insert(alias.id.name.as_str());
            }
            AstKind::TSInterfaceDeclaration(interface) => {
                names.local_types.insert(interface.id.name.as_str());
            }
            AstKind::ImportDeclaration(import) if import.source.value == "express" => names.express(import),
            _ => {}
        }
    }
    names
}

impl<'a> Names<'a> {
    fn express(&mut self, import: &'a ImportDeclaration<'a>) {
        for specifier in import.specifiers.iter().flatten() {
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) if named.imported.name() == "NextFunction" => {
                    self.next_functions.insert(named.local.name.as_str());
                }
                ImportDeclarationSpecifier::ImportSpecifier(_) => {}
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    self.express_namespaces.insert(default.local.name.as_str());
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                    self.express_namespaces.insert(namespace.local.name.as_str());
                }
            }
        }
    }

    fn is_next_function(&self, written: &TSType) -> bool {
        let TSType::TSTypeReference(reference) = written else {
            return false;
        };
        match &reference.type_name {
            TSTypeName::IdentifierReference(name) => self.next_functions.contains(name.name.as_str()),
            TSTypeName::QualifiedName(name) => {
                name.right.name == "NextFunction"
                    && matches!(
                        &name.left,
                        TSTypeName::IdentifierReference(left) if self.express_namespaces.contains(left.name.as_str())
                    )
            }
            TSTypeName::ThisExpression(_) => false,
        }
    }

    /// A type its author can change here: written out in place, or declared in this file.
    fn changeable(&self, written: &TSType) -> bool {
        match written {
            TSType::TSFunctionType(_) | TSType::TSConstructorType(_) | TSType::TSTypeLiteral(_) => true,
            TSType::TSParenthesizedType(inner) => self.changeable(&inner.type_annotation),
            TSType::TSUnionType(union) => union.types.iter().any(|member| self.changeable(member)),
            TSType::TSIntersectionType(both) => both.types.iter().any(|member| self.changeable(member)),
            TSType::TSTypeReference(reference) => matches!(
                &reference.type_name,
                TSTypeName::IdentifierReference(name) if self.local_types.contains(name.name.as_str())
            ),
            _ => false,
        }
    }
}

fn parameters(callable: Callable<'_>) -> &FormalParameters<'_> {
    match callable {
        Callable::Function(function) => &function.params,
        Callable::Arrow(arrow) => &arrow.params,
    }
}

fn all_left_to_surroundings(list: &FormalParameters) -> bool {
    list.rest.is_none()
        && list.items.iter().all(|parameter| {
            parameter.type_annotation.is_none()
                && parameter.initializer.is_none()
                && !matches!(parameter.pattern, BindingPattern::AssignmentPattern(_))
        })
}

/// Where a function written as a value takes its type from.
#[derive(Default)]
struct Surroundings<'a> {
    declared: Option<&'a TSType<'a>>,
    checked: Vec<&'a TSType<'a>>,
}

impl Surroundings<'_> {
    /// A variable or property with no type on it takes one from nowhere: its author owns the list.
    fn typed(self) -> Option<Self> {
        (self.declared.is_some() || !self.checked.is_empty()).then_some(self)
    }
}

fn surroundings<'a>(shape: &Shape<'_, 'a>, index: u32) -> Option<Surroundings<'a>> {
    let mut found = Surroundings::default();
    match shape.kind(index) {
        AstKind::ObjectProperty(property) => return is_method_property(property).then_some(found),
        AstKind::Function(function) if function.r#type != FunctionType::FunctionExpression => return None,
        AstKind::ArrowFunctionExpression(_) | AstKind::Function(_) => {}
        _ => return None,
    }
    let mut top = index;
    let mut parent = shape.tree.parent(top)?;
    while is_wrapper(shape.kind(parent)) {
        match shape.kind(parent) {
            AstKind::TSAsExpression(cast) => found.checked.push(&cast.type_annotation),
            AstKind::TSSatisfiesExpression(check) => found.checked.push(&check.type_annotation),
            _ => {}
        }
        top = parent;
        parent = shape.tree.parent(top)?;
    }
    let is_top = |span: oxc_span::Span| shape.tree.is_span(top, span);
    match shape.kind(parent) {
        AstKind::CallExpression(call) if !is_top(call.callee.span()) => {}
        AstKind::NewExpression(call) if !is_top(call.callee.span()) => {}
        AstKind::ObjectProperty(property) if is_top(property.value.span()) => {}
        AstKind::JSXExpressionContainer(_)
            if matches!(
                shape.parent_kind(parent),
                Some(AstKind::JSXAttribute(_) | AstKind::JSXElement(_) | AstKind::JSXFragment(_))
            ) => {}
        AstKind::VariableDeclarator(declarator) => {
            found.declared = declarator
                .type_annotation
                .as_ref()
                .map(|written| &written.type_annotation);
            return found.typed();
        }
        AstKind::PropertyDefinition(property) if property.value.as_ref().is_some_and(|value| is_top(value.span())) => {
            found.declared = property
                .type_annotation
                .as_ref()
                .map(|written| &written.type_annotation);
            return found.typed();
        }
        AstKind::ArrayExpression(_)
            if matches!(
                shape.parent_kind(parent),
                Some(AstKind::CallExpression(_) | AstKind::NewExpression(_))
            ) => {}
        AstKind::ExportDefaultDeclaration(_) if !found.checked.is_empty() => {}
        _ => return None,
    }
    Some(found)
}

/// Whether the function is written in place as an argument of one of these methods.
fn argument_of(shape: &Shape, index: u32, methods: &[&str]) -> bool {
    let top = shape.unwrapped(index);
    let Some(AstKind::CallExpression(call)) = shape.parent_kind(top) else {
        return false;
    };
    !shape.tree.is_span(top, call.callee.span())
        && call
            .callee
            .as_member_expression()
            .and_then(oxc_ast::ast::MemberExpression::static_property_name)
            .is_some_and(|name| methods.iter().any(|method| name == *method))
}

pub fn is_list_callback(shape: &Shape, index: u32) -> bool {
    argument_of(shape, index, &LIST_CALLS)
}

impl<'a> Signatures<'a> {
    pub fn of(shape: &Shape<'_, 'a>, display: &str) -> Signatures<'a> {
        let typed = [".ts", ".tsx", ".mts", ".cts"]
            .iter()
            .any(|extension| display.ends_with(extension));
        Signatures {
            names: declarations(shape),
            typed,
        }
    }

    pub fn fixes(&self, shape: &Shape<'_, 'a>, index: u32) -> bool {
        let Some((callable, _)) = shape.callable(index) else {
            return false;
        };
        let list = parameters(callable);
        if !self.typed {
            return shape.parameters(index) == ERROR_HANDLER_PARAMETERS && argument_of(shape, index, &LIST_REDUCERS);
        }
        if self.ends_in_next(list, shape.parameters(index)) {
            return true;
        }
        surroundings(shape, index).is_some_and(|around| {
            let written = around.declared.iter().chain(around.checked.iter());
            if written.into_iter().any(|written| self.names.changeable(written)) {
                return false;
            }
            all_left_to_surroundings(list) || matches!(around.declared, Some(TSType::TSTypeReference(_)))
        })
    }

    fn ends_in_next(&self, list: &FormalParameters, count: u32) -> bool {
        count == ERROR_HANDLER_PARAMETERS
            && list
                .items
                .last()
                .and_then(|last| last.type_annotation.as_ref())
                .is_some_and(|written| self.names.is_next_function(&written.type_annotation))
    }
}
