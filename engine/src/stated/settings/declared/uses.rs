use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_semantic::{NodeId, Semantic, SymbolId};
use std::collections::BTreeSet;

const LISTING: &[&str] = &["shape", "keyof", "def", "_def", "_zod", "entries"];
const TAKING: &[&str] = &[
    "object",
    "strictObject",
    "looseObject",
    "extend",
    "safeExtend",
    "merge",
    "and",
];

#[derive(Default)]
pub struct Uses {
    pub exported: BTreeSet<String>,
    pub listed: bool,
}

fn takes_schema(call: &CallExpression) -> bool {
    match call.callee.get_inner_expression() {
        Expression::Identifier(id) => id.name == "createEnv",
        Expression::StaticMemberExpression(member) => TAKING.contains(&member.property.name.as_str()),
        _ => false,
    }
}

fn in_group(semantic: &Semantic, property: NodeId) -> bool {
    let nodes = semantic.nodes();
    match nodes.parent_kind(nodes.parent_id(property)) {
        AstKind::CallExpression(call) => takes_schema(call),
        _ => true,
    }
}

impl Uses {
    fn used(&mut self, semantic: &Semantic, node: NodeId) {
        let nodes = semantic.nodes();
        let parent = nodes.parent_id(node);
        self.listed |= match nodes.kind(parent) {
            AstKind::StaticMemberExpression(member) => LISTING.contains(&member.property.name.as_str()),
            AstKind::CallExpression(call) => !takes_schema(call),
            AstKind::ObjectProperty(_) => !in_group(semantic, parent),
            AstKind::ExportSpecifier(specifier) => {
                self.exported.insert(specifier.exported.name().to_string());
                false
            }
            AstKind::TSTypeQuery(_) | AstKind::SpreadElement(_) | AstKind::VariableDeclarator(_) => false,
            _ => true,
        };
    }

    pub fn of(semantic: &Semantic, symbols: &BTreeSet<SymbolId>) -> Uses {
        let mut uses = Uses::default();
        let (nodes, scoping) = (semantic.nodes(), semantic.scoping());
        for symbol in symbols {
            let declarator = scoping.symbol_declaration(*symbol);
            if matches!(
                nodes.parent_kind(nodes.parent_id(declarator)),
                AstKind::ExportDeclaration(_)
            ) {
                uses.exported.insert(scoping.symbol_name(*symbol).to_string());
            }
            for reference in scoping.get_resolved_references(*symbol) {
                uses.used(semantic, reference.node_id());
            }
        }
        uses
    }
}
