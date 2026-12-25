//! The imported type that a name or a member is written with.
use super::{Origin, Sources};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, TSType, TSTypeName};
use oxc_semantic::SymbolId;

pub(super) fn of_type(written: (&str, &str)) -> Option<Origin> {
    match written {
        ("net" | "tls", "Socket" | "TLSSocket") | ("fs", "ReadStream") => Some(Origin::Local),
        ("http" | "https" | "http2", "IncomingMessage") => Some(Origin::Http),
        _ => None,
    }
}

impl<'b> Sources<'b> {
    /// `Socket`, `net.Socket` or `Socket | undefined`.
    fn type_name(&self, written: &TSType) -> Option<(&'b str, &'b str)> {
        match written {
            TSType::TSTypeReference(reference) => match &reference.type_name {
                TSTypeName::IdentifierReference(name) => self.imported(self.nodes.symbol(name)?),
                TSTypeName::QualifiedName(qualified) => {
                    let TSTypeName::IdentifierReference(owner) = &qualified.left else {
                        return None;
                    };
                    let module = self.imported(self.nodes.symbol(owner)?)?.0;
                    Some((module, self.nodes.text(qualified.right.span)))
                }
                TSTypeName::ThisExpression(_) => None,
            },
            TSType::TSUnionType(union) => union.types.iter().find_map(|each| self.type_name(each)),
            _ => None,
        }
    }

    pub(super) fn symbol_type(&self, symbol: SymbolId) -> Option<(&'b str, &'b str)> {
        let nodes = self.nodes.semantic.nodes();
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let written = [declared]
            .into_iter()
            .chain(nodes.ancestor_ids(declared))
            .take(2)
            .find_map(|id| match nodes.kind(id) {
                AstKind::FormalParameter(parameter) => parameter.type_annotation.as_deref(),
                AstKind::VariableDeclarator(declarator) => declarator.type_annotation.as_deref(),
                _ => None,
            })?;
        self.type_name(&written.type_annotation)
    }

    pub(super) fn typed(&self, expression: &Expression) -> Option<(&'b str, &'b str)> {
        match expression.get_inner_expression() {
            Expression::Identifier(name) => self.symbol_type(self.nodes.symbol(name)?),
            other => self.type_name(&self.class_member(other)?.written?.type_annotation),
        }
    }
}
