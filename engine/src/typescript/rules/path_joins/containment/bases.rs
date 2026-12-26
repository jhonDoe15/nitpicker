//! `bases/base-paths.mts` and the containment tests built on it: `full.startsWith(base + sep)`, negated or not, alone or
//! next to a comparison that also lets the base itself through (`full === base || full.startsWith(base + sep)`).
use super::{Check, Containment, last_quasi_cooked, operator_of, wrapped};
use crate::typescript::rules::path_joins::quasi_cooked;
use crate::typescript::rules::security_values::{resolve_constant, string_value, variable_of};
use crate::typescript::rules::support::nodes::logical_operands;
use crate::typescript::rules::support::view::Node;

const SEPARATORS: [&str; 2] = ["/", "\\"];

fn opposite(wanted: Containment) -> Containment {
    if wanted == Containment::Inside {
        Containment::Outside
    } else {
        Containment::Inside
    }
}

fn negated(node: Node) -> Option<Node> {
    let test = wrapped(node);
    let negates = test.is("UnaryExpression") && test.text("operator").as_deref() == Some("!");
    test.node("argument").filter(|_| negates)
}

fn member_names(node: Node) -> (Vec<String>, Node) {
    let (mut names, mut root) = (Vec::new(), wrapped(node));
    while let Some(owner) = root
        .node("object")
        .filter(|_| root.is("MemberExpression") && !root.flag("computed"))
    {
        let property = root.node("property");
        let private = if property.is_some_and(|property| property.is("PrivateIdentifier")) {
            "#"
        } else {
            ""
        };
        names.push(format!(
            "{private}{}",
            property.and_then(|property| property.name()).unwrap_or_default()
        ));
        root = wrapped(owner);
    }
    (names, root)
}

impl<'s> Check<'_, '_, '_, 's> {
    fn is_separator_text(&self, node: Node<'s>) -> bool {
        self.is_separator(node) || string_value(Some(node)).is_some_and(|text| SEPARATORS.contains(&text.as_ref()))
    }

    /// `baseOf`: the base a prefix is built from, when nothing but a separator follows it.
    fn base_of(&self, prefix: Node<'s>) -> Option<Node<'s>> {
        let resolved = resolve_constant(self.scope.scopes, Some(wrapped(prefix)))?;
        if resolved.is("BinaryExpression") {
            let separated =
                resolved.text("operator").as_deref() == Some("+") && self.is_separator_text(resolved.node("right")?);
            return resolved.node("left").filter(|_| separated);
        }
        let expressions = resolved.nodes("expressions");
        if !resolved.is("TemplateLiteral") || quasi_cooked(resolved, 0).as_deref() != Some("") {
            return None;
        }
        let separated = match expressions.as_slice() {
            [_] => last_quasi_cooked(resolved).is_some_and(|text| SEPARATORS.contains(&text.as_str())),
            [_, separator] => {
                let bare = (1..3).all(|index| quasi_cooked(resolved, index).as_deref() == Some(""));
                bare && self.is_separator_text(*separator)
            }
            _ => false,
        };
        expressions.first().copied().filter(|_| separated)
    }

    fn is_same_base(&self, left: Node<'s>, right: Node<'s>) -> bool {
        let ((names, one), (others, other)) = (member_names(left), member_names(right));
        if names != others {
            return false;
        }
        if !one.is("Identifier") || !other.is("Identifier") {
            return one.is("ThisExpression") && other.is("ThisExpression");
        }
        one.name() == other.name() && variable_of(self.scope.scopes, one) == variable_of(self.scope.scopes, other)
    }

    fn prefix_containment(&self, node: Node<'s>) -> Option<Containment> {
        match negated(node) {
            Some(argument) => self.direct_containment(argument).map(opposite),
            None => self.direct_containment(wrapped(node)),
        }
    }

    fn base_tested(&self, node: Node<'s>, wanted: Containment) -> Option<Node<'s>> {
        let test = if wanted == Containment::Outside {
            negated(node)?
        } else {
            node
        };
        let prefix = wrapped(test).list("arguments").first().copied().flatten()?;
        (self.prefix_containment(node) == Some(wanted))
            .then(|| self.base_of(prefix))
            .flatten()
    }

    fn compares_path(&self, node: Node<'s>, wanted: Containment) -> Option<Node<'s>> {
        let test = wrapped(node);
        let operators = if wanted == Containment::Inside {
            ["===", "=="]
        } else {
            ["!==", "!="]
        };
        if !test.is("BinaryExpression")
            || !test
                .text("operator")
                .is_some_and(|operator| operators.contains(&operator.as_ref()))
        {
            return None;
        }
        let (left, right) = (test.node("left")?, test.node("right")?);
        if self.is_path_of(left) {
            Some(right)
        } else {
            self.is_path_of(right).then_some(left)
        }
    }

    fn allows_the_base(&self, node: Node<'s>, wanted: Containment) -> bool {
        let operands = logical_operands(wrapped(node), operator_of(opposite(wanted)));
        let bases: Vec<Option<Node>> = operands
            .iter()
            .map(|operand| self.base_tested(*operand, wanted))
            .collect();
        let Some(base) = bases.iter().flatten().next().copied() else {
            return false;
        };
        operands.iter().zip(&bases).all(|(operand, found)| {
            let compared = found.or_else(|| self.compares_path(*operand, wanted));
            compared.is_some_and(|compared| self.is_same_base(compared, base))
        })
    }

    fn stated_containment(&self, node: Node<'s>) -> Option<Containment> {
        let grouped = || {
            [Containment::Inside, Containment::Outside]
                .into_iter()
                .find(|wanted| self.allows_the_base(node, *wanted))
        };
        self.prefix_containment(node).or_else(grouped)
    }

    pub(super) fn containment(&self, node: Node<'s>) -> Option<Containment> {
        match negated(node) {
            Some(argument) => self.stated_containment(argument).map(opposite),
            None => self.stated_containment(node),
        }
    }
}
