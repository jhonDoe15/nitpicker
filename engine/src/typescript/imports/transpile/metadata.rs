//! What decorators change about a file's imports. Under `emitDecoratorMetadata` the compiler writes the types of
//! decorated declarations into the JavaScript, so an import that such an annotation names stays even when nothing
//! else reads it.
use crate::typescript::ParsedFile;
use oxc_ast::ast::{AccessorProperty, CallExpression, Class, ClassElement, Decorator, Expression, FormalParameter};
use oxc_ast::ast::{Function, ImportExpression, MethodDefinition, MethodDefinitionKind, PropertyDefinition};
use oxc_ast::ast::{TSType, TSTypeAnnotation, TSTypeName};
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::Semantic;
use oxc_syntax::symbol::SymbolId;

pub(super) fn has_decorator(parsed: &ParsedFile) -> bool {
    let mut found = Decorated::default();
    found.visit_program(parsed.program);
    found.any
}

/// Whether a decorator holds an `import()` or `require` call, which lowering the decorator moves behind its class.
pub(super) fn has_call_in_decorator(parsed: &ParsedFile) -> bool {
    let mut found = Decorated::default();
    found.visit_program(parsed.program);
    found.loads
}

#[derive(Default)]
struct Decorated {
    depth: u32,
    any: bool,
    loads: bool,
}

impl<'a> Visit<'a> for Decorated {
    fn visit_decorator(&mut self, it: &Decorator<'a>) {
        self.any = true;
        self.depth += 1;
        walk::walk_decorator(self, it);
        self.depth -= 1;
    }

    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        self.loads |= self.depth > 0;
        walk::walk_import_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        self.loads |= self.depth > 0 && matches!(&it.callee, Expression::Identifier(name) if name.name == "require");
        walk::walk_call_expression(self, it);
    }
}

/// The bindings the metadata names, or `None` when that depends on `strictNullChecks` and the setting is not known.
pub(in crate::typescript::imports) fn metadata_uses(
    parsed: &ParsedFile,
    semantic: &Semantic,
    loose_nulls: Option<bool>,
) -> Option<Vec<SymbolId>> {
    let mut metadata = Metadata {
        semantic,
        loose_nulls,
        used: Vec::new(),
        unsure: false,
    };
    metadata.visit_program(parsed.program);
    (!metadata.unsure).then_some(metadata.used)
}

struct Metadata<'s, 'a> {
    semantic: &'s Semantic<'a>,
    loose_nulls: Option<bool>,
    used: Vec<SymbolId>,
    unsure: bool,
}

impl<'a> Metadata<'_, 'a> {
    fn mark(&mut self, annotation: Option<&TSTypeAnnotation<'a>>) {
        if let Some(annotation) = annotation {
            self.mark_type(&annotation.type_annotation);
        }
    }

    fn mark_type(&mut self, written: &TSType<'a>) {
        let strict = entity(written, false);
        let loose = entity(written, true);
        let name = match self.loose_nulls {
            Some(true) => loose,
            Some(false) => strict,
            None => {
                self.unsure |= strict.map(root) != loose.map(root);
                strict
            }
        };
        if let Some(Some(reference)) = name.map(root) {
            let symbol = self.semantic.scoping().get_reference(reference).symbol_id();
            self.used.extend(symbol);
        }
    }

    fn signature(&mut self, function: &Function<'a>) {
        if let Some(this) = &function.this_param {
            self.mark(this.type_annotation.as_deref());
        }
        for parameter in &function.params.items {
            self.mark(parameter.type_annotation.as_deref());
        }
        if let Some(rest) = &function.params.rest
            && let Some(annotation) = &rest.type_annotation
        {
            match &annotation.type_annotation {
                TSType::TSArrayType(array) => self.mark_type(&array.element_type),
                TSType::TSTypeReference(reference) => {
                    if let Some(arguments) = &reference.type_arguments
                        && let [only] = arguments.params.as_slice()
                    {
                        self.mark_type(only);
                    }
                }
                _ => {}
            }
        }
    }

    fn method(&mut self, class: &Class<'a>, method: &MethodDefinition<'a>) {
        let function = &method.value;
        if function.body.is_none() {
            return;
        }
        let decorated = |parameter: &FormalParameter| !parameter.decorators.is_empty();
        let in_parameters = function.params.items.iter().any(decorated)
            || function
                .params
                .rest
                .as_ref()
                .is_some_and(|rest| !rest.decorators.is_empty());
        let own = !method.decorators.is_empty();
        let whole = in_parameters || (own && method.kind == MethodDefinitionKind::Method);
        if whole {
            self.signature(function);
            self.mark(function.return_type.as_deref());
        }
        if own && matches!(method.kind, MethodDefinitionKind::Get | MethodDefinitionKind::Set) {
            let written = accessor_type(method).or_else(|| {
                let name = method.key.static_name()?;
                class.body.body.iter().find_map(|element| match element {
                    ClassElement::MethodDefinition(other)
                        if other.kind != method.kind
                            && other.r#static == method.r#static
                            && other.key.static_name().as_ref() == Some(&name) =>
                    {
                        accessor_type(other)
                    }
                    _ => None,
                })
            });
            self.mark(written);
        }
    }
}

fn accessor_type<'n, 'a>(method: &'n MethodDefinition<'a>) -> Option<&'n TSTypeAnnotation<'a>> {
    match method.kind {
        MethodDefinitionKind::Get => method.value.return_type.as_deref(),
        _ => method
            .value
            .params
            .items
            .first()
            .and_then(|parameter| parameter.type_annotation.as_deref()),
    }
}

/// The type name the compiler serialises for an annotation, as `getEntityNameForDecoratorMetadata` picks it.
fn entity<'n, 'a>(written: &'n TSType<'a>, loose: bool) -> Option<&'n TSTypeName<'a>> {
    match written {
        TSType::TSTypeReference(reference) => Some(&reference.type_name),
        TSType::TSParenthesizedType(inner) => entity(&inner.type_annotation, loose),
        TSType::TSUnionType(union) => common(union.types.iter(), loose),
        TSType::TSIntersectionType(intersection) => common(intersection.types.iter(), loose),
        TSType::TSConditionalType(condition) => {
            common([&condition.true_type, &condition.false_type].into_iter(), loose)
        }
        _ => None,
    }
}

/// The one plain name that every member of a union, intersection or conditional type serialises to.
fn common<'n, 'a: 'n>(members: impl Iterator<Item = &'n TSType<'a>>, loose: bool) -> Option<&'n TSTypeName<'a>> {
    let mut shared: Option<&TSTypeName> = None;
    for mut member in members {
        while let TSType::TSParenthesizedType(inner) = member {
            member = &inner.type_annotation;
        }
        let empty = matches!(member, TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_));
        if matches!(member, TSType::TSNeverKeyword(_)) || (loose && empty) {
            continue;
        }
        let name = entity(member, loose)?;
        if let Some(first) = shared {
            match (first, name) {
                (TSTypeName::IdentifierReference(a), TSTypeName::IdentifierReference(b)) if a.name == b.name => {}
                _ => return None,
            }
        } else {
            shared = Some(name);
        }
    }
    shared
}

fn root(name: &TSTypeName) -> Option<oxc_syntax::reference::ReferenceId> {
    match name {
        TSTypeName::IdentifierReference(identifier) => identifier.reference_id.get(),
        TSTypeName::QualifiedName(qualified) => root(&qualified.left),
        TSTypeName::ThisExpression(_) => None,
    }
}

impl<'a> Visit<'a> for Metadata<'_, 'a> {
    fn visit_class(&mut self, it: &Class<'a>) {
        let constructor = it.body.body.iter().find_map(|element| match element {
            ClassElement::MethodDefinition(method)
                if method.kind == MethodDefinitionKind::Constructor && method.value.body.is_some() =>
            {
                Some(method)
            }
            _ => None,
        });
        if let Some(constructor) = constructor.filter(|_| !it.decorators.is_empty()) {
            self.signature(&constructor.value);
        }
        for element in &it.body.body {
            if let ClassElement::MethodDefinition(method) = element {
                self.method(it, method);
            }
        }
        walk::walk_class(self, it);
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        if !it.decorators.is_empty() {
            self.mark(it.type_annotation.as_deref());
        }
        walk::walk_property_definition(self, it);
    }

    fn visit_accessor_property(&mut self, it: &AccessorProperty<'a>) {
        if !it.decorators.is_empty() {
            self.mark(it.type_annotation.as_deref());
        }
        walk::walk_accessor_property(self, it);
    }
}
