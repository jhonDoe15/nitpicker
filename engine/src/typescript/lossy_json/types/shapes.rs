//! Types made of parts of other types: tuples, indexed access, the utility types and qualified names.
use super::{Lost, Reading, SAME_SHAPE};
use crate::typescript::row_fetches::find::Module;
use oxc_ast::ast::{
    TSIndexedAccessType, TSLiteral, TSQualifiedName, TSTupleElement, TSTupleType, TSType, TSTypeName,
    TSTypeParameterInstantiation, TSTypeReference,
};

/// The names that a literal type, or a union of them, spells out.
fn keys(written: &TSType) -> Option<Vec<String>> {
    match written {
        TSType::TSLiteralType(literal) => match &literal.literal {
            TSLiteral::StringLiteral(text) => Some(vec![text.value.as_str()?.to_string()]),
            _ => None,
        },
        TSType::TSUnionType(union) => {
            let each: Option<Vec<Vec<String>>> = union.types.iter().map(keys).collect();
            Some(each?.concat())
        }
        _ => None,
    }
}

impl Reading {
    pub(super) fn tuple(&mut self, module: Module, tuple: &TSTupleType) {
        for element in &tuple.element_types {
            match element {
                TSTupleElement::TSOptionalType(inner) => self.read(module, &inner.type_annotation),
                TSTupleElement::TSRestType(inner) => self.read(module, &inner.type_annotation),
                TSTupleElement::TSNamedTupleMember(inner) => {
                    if let Some(written) = inner.element_type.as_ts_type() {
                        self.read(module, written);
                    }
                }
                other => {
                    if let Some(written) = other.as_ts_type() {
                        self.read(module, written);
                    }
                }
            }
        }
    }

    /// `Row['span']`.
    pub(super) fn indexed(&mut self, module: Module, access: &TSIndexedAccessType) {
        let Some(names) = keys(&access.index_type) else { return };
        let inner = self.apart(module, &access.object_type);
        for lost in inner {
            if let Some((first, rest)) = lost.path.split_first()
                && names.contains(first)
            {
                let path = self.path.iter().cloned().chain(rest.to_vec()).collect();
                self.lost.push(Lost { path, kind: lost.kind });
            }
        }
    }

    pub(super) fn utility(&mut self, module: Module, name: &str, arguments: Option<&TSTypeParameterInstantiation>) {
        let Some(arguments) = arguments else { return };
        let params = &arguments.params;
        if matches!(name, "Pick" | "Omit") {
            let (Some(object), Some(names)) = (params.first(), params.get(1).and_then(keys)) else {
                return;
            };
            let depth = self.path.len();
            let from = self.lost.len();
            self.read(module, object);
            let found = self.lost.split_off(from);
            let kept = found.into_iter().filter(|lost| {
                let named = lost.path.get(depth).is_some_and(|first| names.contains(first));
                named == (name == "Pick")
            });
            return self.lost.extend(kept.collect::<Vec<_>>());
        }
        let place = if name == "Record" {
            Some(1)
        } else {
            SAME_SHAPE.contains(&name).then_some(0)
        };
        if let Some(inner) = place.and_then(|place| params.get(place)) {
            self.read(module, inner);
        }
    }

    /// `Types.Row`, where `Types` is a whole module of the project.
    pub(super) fn qualified(&mut self, module: Module, qualified: &TSQualifiedName, reference: &TSTypeReference) {
        let TSTypeName::IdentifierReference(left) = &qualified.left else {
            return;
        };
        let right = qualified.right.name.as_str();
        if self.schema_type(module, &left.name, right, reference.type_arguments.as_deref()) {
            return;
        }
        if let Some(source) = namespace(module, &left.name) {
            self.file(module, source, right, &[], 1);
        }
    }
}

fn namespace<'b>(module: Module<'b, '_>, local: &str) -> Option<&'b str> {
    use oxc_ast::ast::{ImportDeclarationSpecifier, Statement};
    module.program.body.iter().find_map(|statement| {
        let Statement::ImportDeclaration(import) = statement else {
            return None;
        };
        let named = import.specifiers.iter().flatten().any(|specifier| {
            matches!(specifier, ImportDeclarationSpecifier::ImportNamespaceSpecifier(each) if each.local.name == local)
        });
        import.source.value.as_str().filter(|_| named)
    })
}
