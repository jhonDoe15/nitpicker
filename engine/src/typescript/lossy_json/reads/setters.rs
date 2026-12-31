//! The state that a setter of `useState` writes.
use crate::typescript::support::nodes::Nodes;
use oxc_ast::ast::{BindingPattern, Expression, TSType};
use oxc_semantic::SymbolId;

pub struct State<'b> {
    pub value: Option<SymbolId>,
    pub written: Option<&'b TSType<'b>>,
}

/// The state that `symbol` sets, when it is the second name of `const [value, setValue] = useState()`.
pub fn state_of<'b>(nodes: &Nodes<'b>, symbol: SymbolId) -> Option<State<'b>> {
    let declarator = nodes.declarator(symbol)?;
    let BindingPattern::ArrayPattern(pattern) = &declarator.id else {
        return None;
    };
    let second = pattern.elements.get(1)?.as_ref()?.get_binding_identifier()?;
    if second.symbol_id.get() != Some(symbol) {
        return None;
    }
    let Expression::CallExpression(call) = declarator.init.as_ref()?.get_inner_expression() else {
        return None;
    };
    if !matches!(&call.callee, Expression::Identifier(name) if name.name == "useState") {
        return None;
    }
    let first = pattern.elements.first().and_then(Option::as_ref);
    Some(State {
        value: first.and_then(|first| first.get_binding_identifier()?.symbol_id.get()),
        written: call
            .type_arguments
            .as_ref()
            .and_then(|arguments| arguments.params.first()),
    })
}
