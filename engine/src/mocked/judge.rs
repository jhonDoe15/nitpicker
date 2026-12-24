use super::file::{Source, Stubs, children};
use crate::engine::source::parent;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

const ONE_VALUE: [&str; 4] = ["assertTrue", "assertFalse", "assertNull", "assertNotNull"];
const TWO_VALUES: [&str; 3] = ["assertEquals", "assertSame", "assertNotEquals"];
const OTHER_CHECKS: [&str; 6] = ["assert", "expect", "andExpect", "fail", "should", "verify"];

struct Call<'a> {
    mock: &'a str,
    method: &'a str,
}

struct Scope<'a> {
    locals: HashMap<&'a str, Node<'a>>,
    mocks: HashMap<&'a str, bool>,
}

struct Operands<'a> {
    values: Vec<Node<'a>>,
    expected: Vec<Node<'a>>,
    subject: Option<usize>,
}

fn literal(value: &str) -> bool {
    value.starts_with(|first: char| first == '"' || first.is_ascii_digit())
        || ["true", "false", "null"].contains(&value)
}

impl<'a> Source<'a> {
    fn scope(
        &self,
        body: Node<'a>,
        fields: &HashMap<&'a str, bool>,
        parameters: &[&'a str],
    ) -> Scope<'a> {
        let mut mocks = fields.clone();
        let mut locals = HashMap::new();
        let mut unsure = parameters.to_vec();
        Self::walk(body, 0, &mut |node| match node.kind() {
            "assignment_expression" => unsure.push(self.field(node, "left")),
            "lambda_expression" => {
                if let Some(given) = node.child_by_field_name("parameters") {
                    let names = std::iter::once(given).chain(children(given));
                    unsure.extend(names.map(|name| self.of(name)));
                }
            }
            "formal_parameter" | "resource" | "enhanced_for_statement" => {
                unsure.push(self.field(node, "name"));
            }
            "local_variable_declaration" => {
                self.declare(node, &mut mocks);
                for part in children(node) {
                    if let Some(value) = part.child_by_field_name("value")
                        && locals.insert(self.field(part, "name"), value).is_some()
                    {
                        unsure.push(self.field(part, "name"));
                    }
                }
            }
            _ => {}
        });
        for name in unsure {
            locals.remove(name);
            mocks.remove(name);
        }
        Scope { locals, mocks }
    }

    fn call(&self, node: Node<'a>, scope: &Scope<'a>) -> Option<Call<'a>> {
        let node = match node.kind() {
            "identifier" => *scope.locals.get(self.of(node))?,
            _ => node,
        };
        if node.kind() != "method_invocation" {
            return None;
        }
        let object = self.field(node, "object");
        let mock = object.strip_prefix("this.").unwrap_or(object);
        let fixed = self.arguments(node).into_iter().all(|one| {
            let created = scope.locals.get(self.of(one));
            created.is_some_and(|value| value.kind() == "object_creation_expression")
                || one.kind() != "identifier" && self.inert(one)
                || self.constant(one)
        });
        scope
            .mocks
            .get(mock)
            .copied()
            .unwrap_or(false)
            .then_some(())
            .filter(|()| fixed)
            .map(|()| Call {
                mock,
                method: self.field(node, "name"),
            })
    }

    pub(super) fn constant(&self, node: Node) -> bool {
        let text = self.of(node);
        let name = text.rsplit('.').next().unwrap_or(text);
        node.kind().ends_with("_literal")
            || matches!(node.kind(), "true" | "false")
            || matches!(node.kind(), "identifier" | "field_access")
                && name.len() > 1
                && !name.chars().any(char::is_lowercase)
    }

    fn operands(&self, call: Node<'a>) -> Option<Operands<'a>> {
        let given = self.arguments(call);
        let name = self.field(call, "name");
        let plain = |values| Operands {
            values,
            expected: Vec::new(),
            subject: None,
        };
        if ONE_VALUE.contains(&name) && !given.is_empty() {
            let message = given[0].kind() == "string_literal";
            let at = if message { given.len() - 1 } else { 0 };
            return Some(plain(vec![given[at]]));
        }
        if TWO_VALUES.contains(&name) && given.len() >= 2 {
            return Some(plain(given));
        }
        let mut subject = call.child_by_field_name("object")?;
        while self.field(subject, "name") != "assertThat" {
            subject = subject.child_by_field_name("object")?;
        }
        if ["as", "describedAs"].contains(&name) {
            return None;
        }
        Some(Operands {
            values: vec![*self.arguments(subject).first()?],
            expected: given,
            subject: Some(subject.id()),
        })
    }

    fn vacuous(
        &self,
        operands: &Operands<'a>,
        scope: &Scope<'a>,
        stubs: &Stubs<'a>,
    ) -> Option<&'a str> {
        let Operands {
            values, expected, ..
        } = operands;
        let asked: Vec<Call> = values
            .iter()
            .filter_map(|value| self.call(*value, scope))
            .collect();
        let [call] = asked.as_slice() else {
            return None;
        };
        let returned = stubs.get(&(call.mock, call.method));
        let stubbed = |other: &Node| returned.is_some_and(|given| given.contains(&self.of(*other)));
        let fixed = values
            .iter()
            .filter(|value| self.call(**value, scope).is_none())
            .chain(expected)
            .all(|other| self.constant(*other) || stubbed(other));
        let stable = returned.is_none_or(|given| {
            given.iter().all(|value| literal(value)) || values.iter().chain(expected).any(stubbed)
        });
        (fixed && stable).then_some(call.mock)
    }

    fn own_calls(
        &self,
        body: Node<'a>,
        scope: &Scope<'a>,
    ) -> HashMap<(&'a str, &'a str, &'a str), usize> {
        let mut found = HashMap::new();
        Self::walk(body, 0, &mut |node| {
            if node.kind() != "method_invocation" {
                return;
            }
            let stubbing = parent(node)
                .and_then(parent)
                .is_some_and(|outer| matches!(self.field(outer, "name"), "when" | "given"));
            let checked = node
                .child_by_field_name("object")
                .is_some_and(|object| matches!(self.field(object, "name"), "verify" | "when"));
            if let Some(call) = self.call(node, scope)
                && !stubbing
                && !checked
            {
                let given = self.field(node, "arguments");
                *found.entry((call.mock, call.method, given)).or_default() += 1;
            }
        });
        found
    }

    fn confirms_itself(
        &self,
        verify: Node<'a>,
        own: &HashMap<(&'a str, &'a str, &'a str), usize>,
    ) -> bool {
        let given = self.arguments(verify);
        let once = given
            .get(1)
            .is_none_or(|mode| self.of(*mode).ends_with("times(1)"));
        let method = parent(verify).filter(|outer| outer.kind() == "method_invocation");
        given.first().zip(method).is_some_and(|(mock, method)| {
            let call = (
                self.of(*mock),
                self.field(method, "name"),
                self.field(method, "arguments"),
            );
            let matched = method
                .child_by_field_name("arguments")
                .map(children)
                .unwrap_or_default();
            let any = !matched.is_empty()
                && matched.iter().all(|one| {
                    one.kind() == "method_invocation" && self.field(*one, "name").starts_with("any")
                });
            let counted = if any {
                own.iter()
                    .filter(|((mock, name, _), _)| *mock == call.0 && *name == call.1)
                    .map(|(_, count)| count)
                    .sum()
            } else {
                own.get(&call).copied().unwrap_or(0)
            };
            once && counted == 1
        })
    }

    pub(super) fn method(
        &self,
        body: Node<'a>,
        parameters: &[&'a str],
        fields: &HashMap<&'a str, bool>,
        stubs: &Stubs<'a>,
        injected: &[&'a str],
    ) -> Option<(usize, &'a str)> {
        let scope = self.scope(body, fields, parameters);
        let built: HashSet<&str> = scope
            .locals
            .iter()
            .filter(|(_, value)| value.kind() == "object_creation_expression")
            .map(|(name, _)| *name)
            .collect();
        let own = self.own_calls(body, &scope);
        let mut first = None;
        let mut meaningful = false;
        let mut consumed = HashSet::new();
        let mut others = Vec::new();
        let mut checked = HashSet::new();
        Self::walk(body, 0, &mut |node| {
            if node.kind() != "method_invocation" {
                return;
            }
            let name = self.field(node, "name");
            if let Some(operands) = self.operands(node) {
                consumed.extend(operands.subject);
                checked.insert(node.id());
                match self.vacuous(&operands, &scope, stubs) {
                    Some(mock) => {
                        first.get_or_insert((node.start_position().row + 1, mock));
                    }
                    None => meaningful = true,
                }
            } else if name == "verify" && self.confirms_itself(node, &own) {
                checked.extend(parent(node).map(|outer| outer.id()));
            } else if name != "assertAll"
                && OTHER_CHECKS.iter().any(|check| name.starts_with(check))
            {
                others.push(node.id());
            }
        });
        let unread = others.iter().any(|id| !consumed.contains(id));
        let owned = scope
            .mocks
            .iter()
            .filter_map(|(name, mock)| mock.then_some(*name))
            .chain(built.iter().copied())
            .chain(injected.iter().copied())
            .collect();
        first.filter(|_| !meaningful && !unread && self.understood(body, &owned, &built, &checked))
    }
}
