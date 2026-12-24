//! Components that lie over the page.
use crate::typescript::row_fetches::find::{Body, Module, function_named};
use crate::typescript::support::nodes::Nodes;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{JSXAttributeItem, JSXElementName, JSXOpeningElement};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

const MAX_DEPTH: usize = 3;
const COVERS: [&str; 16] = [
    "modal",
    "dialog",
    "drawer",
    "sheet",
    "popover",
    "popup",
    "confirm",
    "wizard",
    "overlay",
    "backdrop",
    "lightbox",
    "alert",
    "portal",
    "offcanvas",
    "slideover",
    "fixed",
];

fn has_word(tag: &str, known: &[&str]) -> bool {
    words(tag).iter().any(|word| known.contains(&word.as_str()))
}

pub fn is_cover(tag: &str) -> bool {
    has_word(tag, &COVERS) || tag.starts_with("SlideOver")
}

struct Drawn<'n, 'b> {
    nodes: &'n Nodes<'b>,
    body: Span,
}

impl<'b> Drawn<'_, 'b> {
    fn elements(&self) -> impl Iterator<Item = (NodeId, &'b JSXOpeningElement<'b>)> + '_ {
        self.nodes.within(self.body).filter_map(|(id, kind)| match kind {
            AstKind::JSXOpeningElement(element) => Some((id, element)),
            _ => None,
        })
    }

    /// What is around an element, up to the function that returns it.
    fn above(&self, id: NodeId) -> impl Iterator<Item = AstKind<'b>> + '_ {
        let above = self.nodes.semantic.nodes().ancestor_kinds(id).skip(1);
        above.take_while(|kind| !matches!(kind, AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)))
    }

    /// Its name, class, style or role says that it lies over the page.
    fn is_cover(&self, element: &JSXOpeningElement) -> bool {
        let styled = |attribute: &JSXAttributeItem| match attribute {
            JSXAttributeItem::Attribute(attribute) => {
                let name = self.nodes.text(attribute.name.span());
                let read = matches!(name, "className" | "class" | "style" | "role");
                name == "aria-modal" || read && is_cover(self.nodes.text(attribute.span))
            }
            JSXAttributeItem::SpreadAttribute(_) => false,
        };
        is_cover(self.nodes.text(element.name.span())) || element.attributes.iter().any(styled)
    }

    /// A button that opens the cover stays on the page.
    fn stays(&self, id: NodeId, element: &JSXOpeningElement) -> bool {
        let tag = self.nodes.text(element.name.span());
        let conditional =
            |kind: AstKind| matches!(kind, AstKind::LogicalExpression(_) | AstKind::ConditionalExpression(_));
        let mut above = self.above(id);
        let beside = matches!(above.next(), Some(AstKind::JSXFragment(_)))
            && !above.any(|kind| matches!(kind, AstKind::JSXElement(_)) || conditional(kind));
        has_word(tag, &["trigger"]) || beside && has_word(tag, &["button"])
    }

    fn is_root(&self, id: NodeId) -> bool {
        !self.above(id).any(|kind| matches!(kind, AstKind::JSXElement(_)))
    }
}

/// A component the project does not declare may cover the page, and one it declares does when what it returns does.
fn may_cover(module: Module, element: &JSXOpeningElement, depth: usize) -> bool {
    let JSXElementName::IdentifierReference(name) = &element.name else {
        return !matches!(element.name, JSXElementName::Identifier(_));
    };
    let mut covering = true;
    function_named(module, &name.name, &mut |found, callable| {
        covering = match callable.body {
            Body::Block(body) => covers(found, &Nodes::of(found.program), body.span, depth + 1),
            Body::Expression(body) => covers(found, &Nodes::of(found.program), body.span(), depth + 1),
        };
    });
    covering
}

pub fn covers(module: Module, nodes: &Nodes, body: Span, depth: usize) -> bool {
    let drawn = Drawn { nodes, body };
    if depth > MAX_DEPTH {
        return true;
    }
    if drawn.elements().any(|(id, element)| drawn.stays(id, element)) {
        return false;
    }
    nodes.text(body).contains("createPortal(")
        || drawn
            .elements()
            .any(|(id, element)| drawn.is_cover(element) || drawn.is_root(id) && may_cover(module, element, depth))
}
