//! What a constructor or a component does with a value it is given.
use super::names::database;
use super::{Flow, Use};
use crate::typescript::lossy_json::project::{Top, declared};
use oxc_ast::AstKind;
use oxc_ast::ast::{ClassElement, Expression, JSXAttributeName, JSXElementName, MethodDefinitionKind, NewExpression};
use oxc_semantic::NodeId;

/// Constructors that read the string or list that arrived and make the real thing of it.
const MAKES: [&str; 9] = [
    "Date",
    "Map",
    "Set",
    "URL",
    "RegExp",
    "Uint8Array",
    "Decimal",
    "BigNumber",
    "Error",
];
impl<'f, 'b> Flow<'f, 'b> {
    pub(super) fn construct(&self, made: &'b NewExpression<'b>, at: usize, path: &[String]) -> Use {
        let Expression::Identifier(class) = made.callee.get_inner_expression() else {
            return self.gone();
        };
        let name = class.name.as_str();
        let own = self.file.module.import(name).is_some() || self.file.nodes.symbol(class).is_some();
        if !own {
            let empty = self.copied && matches!(name, "Set" | "Map") && self.kind.ends_with(name);
            return if empty {
                Use::Needed
            } else if MAKES.contains(&name) || name == "Buffer" {
                Use::Silent
            } else {
                self.gone()
            };
        }
        if database::is_database(self.file, name) {
            return Use::Silent;
        }
        let found = declared(self.file, name, &mut |file, found| {
            let Top::Class(class) = found else { return None };
            let constructor = class.body.body.iter().find_map(|element| match element {
                ClassElement::MethodDefinition(method) if method.kind == MethodDefinitionKind::Constructor => {
                    Some(method)
                }
                _ => None,
            })?;
            let (function, _) = file
                .nodes
                .within(constructor.value.span)
                .find(|(_, kind)| matches!(kind, AstKind::Function(_)))?;
            Some(self.enter(file, function, &constructor.value.params, at, path, None))
        });
        found.flatten().unwrap_or_else(|| self.gone())
    }

    /// `{value}` in JSX: shown as a child, or handed to a component.
    pub(super) fn attribute(&self, container: NodeId, path: &[String]) -> Use {
        let nodes = self.file.nodes.semantic.nodes();
        let AstKind::JSXAttribute(attribute) = nodes.parent_node(container).kind() else {
            return Use::Silent;
        };
        let JSXAttributeName::Identifier(name) = &attribute.name else {
            return self.gone();
        };
        let element = nodes.ancestor_kinds(container).find_map(|kind| match kind {
            AstKind::JSXOpeningElement(element) => Some(element),
            _ => None,
        });
        let Some(element) = element else { return self.gone() };
        let component = match &element.name {
            JSXElementName::IdentifierReference(component) => component.name.as_str(),
            JSXElementName::Identifier(_) => return Use::Silent,
            _ => return self.gone(),
        };
        let mut prop = vec![name.name.to_string()];
        prop.extend_from_slice(path);
        self.named_function(component, 0, &prop, None)
    }
}
