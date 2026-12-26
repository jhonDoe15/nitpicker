//! A holder of process output by its type: one that the file declares with a `stdout` or `stderr` stream.
use super::Sources;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, PropertyKey, TSSignature, TSType, TSTypeAnnotation, TSTypeName};
use oxc_span::GetSpan;

/// A number, a boolean, nothing, or one of a few strings that are written out.
fn is_fixed_size(written: &TSType) -> bool {
    match written {
        TSType::TSNumberKeyword(_) | TSType::TSBooleanKeyword(_) | TSType::TSLiteralType(_) => true,
        TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_) => true,
        TSType::TSUnionType(union) => union.types.iter().all(is_fixed_size),
        _ => false,
    }
}

impl<'b> Sources<'b> {
    /// The name of the type that `transport` or `this.transport` is written with.
    fn written_type(&self, holder: &Expression) -> Option<&'b str> {
        let wanted = match holder.get_inner_expression() {
            Expression::Identifier(name) => name.name.as_str(),
            Expression::StaticMemberExpression(member) if matches!(member.object, Expression::ThisExpression(_)) => {
                member.property.name.as_str()
            }
            _ => return None,
        };
        let annotation = self.nodes.semantic.nodes().iter().find_map(|node| {
            let (name, written): (_, Option<&TSTypeAnnotation>) = match node.kind() {
                AstKind::FormalParameter(each) => (each.pattern.span(), each.type_annotation.as_deref()),
                AstKind::VariableDeclarator(each) => (each.id.span(), each.type_annotation.as_deref()),
                AstKind::PropertyDefinition(each) => (each.key.span(), each.type_annotation.as_deref()),
                _ => return None,
            };
            (self.nodes.text(name) == wanted).then_some(written).flatten()
        })?;
        match &annotation.type_annotation {
            TSType::TSTypeReference(reference) => match &reference.type_name {
                TSTypeName::IdentifierReference(name) => Some(self.nodes.text(name.span)),
                _ => None,
            },
            _ => None,
        }
    }

    fn is_readable(&self, written: &TSType) -> bool {
        let TSType::TSTypeReference(reference) = written else {
            return false;
        };
        match &reference.type_name {
            TSTypeName::IdentifierReference(name) => {
                let imported = self.nodes.symbol(name).and_then(|symbol| self.imported(symbol));
                imported == Some(("stream", "Readable"))
            }
            other => self.nodes.text(other.span()) == "NodeJS.ReadableStream",
        }
    }

    /// The members of an object type, written out or declared in this file under a name.
    fn members(&self, written: &'b TSType<'b>) -> Option<&'b [TSSignature<'b>]> {
        match written {
            TSType::TSTypeLiteral(literal) => Some(&literal.members),
            TSType::TSTypeReference(reference) => match &reference.type_name {
                TSTypeName::IdentifierReference(name) => self.named_members(self.nodes.text(name.span)),
                _ => None,
            },
            _ => None,
        }
    }

    fn named_members(&self, named: &str) -> Option<&'b [TSSignature<'b>]> {
        self.nodes.semantic.nodes().iter().find_map(|node| match node.kind() {
            AstKind::TSInterfaceDeclaration(found) if found.id.name == named && found.extends.is_empty() => {
                Some(found.body.body.as_slice())
            }
            AstKind::TSTypeAliasDeclaration(found) if found.id.name == named => match &found.type_annotation {
                TSType::TSTypeLiteral(literal) => Some(literal.members.as_slice()),
                _ => None,
            },
            _ => None,
        })
    }

    /// Whether a value of the type is a few numbers and booleans, so its text stays short.
    pub(in crate::typescript::rescanned_stream) fn holds_only_numbers(&self, written: &'b TSType<'b>) -> bool {
        self.members(written).is_some_and(|members| {
            members.iter().all(|each| {
                let TSSignature::TSPropertySignature(property) = each else {
                    return false;
                };
                let written = property
                    .type_annotation
                    .as_deref()
                    .map(|written| &written.type_annotation);
                written.is_some_and(is_fixed_size)
            })
        })
    }

    /// Whether the type of the holder says in this file that the member is a stream of Node.
    pub(super) fn declares_stream(&self, holder: &Expression, member: &str) -> bool {
        let named = self.written_type(holder).and_then(|named| self.named_members(named));
        named.is_some_and(|members| {
            members.iter().any(|each| {
                let TSSignature::TSPropertySignature(property) = each else {
                    return false;
                };
                let PropertyKey::StaticIdentifier(key) = &property.key else {
                    return false;
                };
                let written = property.type_annotation.as_deref();
                key.name == member && written.is_some_and(|written| self.is_readable(&written.type_annotation))
            })
        })
    }
}
