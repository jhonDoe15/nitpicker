//! The calls to small tests of the same file read as the test itself: `isAdult(age)` as `age >= 18`.
use crate::conditions::facts::terms::{TermScope, term_of};
use crate::conditions::flow::names::shadowing::shadowed_names;
use crate::conditions::node::{Names, Node, Text, Tree, any, rebuilt, written};
use crate::conditions::unit::Unit;
use crate::near::inline::{is_word, label_of};
use crate::typescript::rules::logic_terms::NamedTest;
use crate::typescript::rules::logic_terms::purity::is_side_effect_free;
use rustc_hash::FxHashMap;
use std::sync::Arc;

const CLOSED_OVER: [&str; 5] = ["assign", "update", "lambda", "declare", "this"];

/// A function that only returns an expression over its parameters.
struct Helper<'u> {
    owner: &'u str,
    name: &'u str,
    parameters: Vec<Text>,
    returned: &'u Tree,
}

/// The helpers by file, name and number of parameters; `None` where two functions share them, or where the only one
/// is no helper.
pub struct HelperTable<'u>(FxHashMap<(&'u str, &'u str, usize), Option<Helper<'u>>>);

fn parameters_of(tree: &Tree) -> Option<Vec<Text>> {
    let named = |parameter: &Tree| {
        let name = parameter.children.get(1).filter(|name| name.is_bound())?;
        name.value.clone()
    };
    tree.child(1).children.iter().map(named).collect()
}

fn returned_by(tree: &Tree) -> Option<&Tree> {
    let block = tree.children.get(2).filter(|body| body.is("block"))?;
    let [only] = &block.children[..] else { return None };
    let returned = only.children.first().filter(|_| only.is("return"));
    returned.filter(|value| !value.is("none"))
}

fn helper_of<'u>(unit: &'u Unit) -> Option<Helper<'u>> {
    let label = label_of(&unit.name).filter(|label| unit.is_final && !label.repeated)?;
    let parameters = parameters_of(&unit.tree)?;
    let returned = returned_by(&unit.tree)?;
    let closes_over = |node: &Tree| {
        CLOSED_OVER.contains(&node.kind)
            || (node.is_bound() && !node.value.as_ref().is_some_and(|value| parameters.contains(value)))
    };
    if any(returned, &closes_over) {
        return None;
    }
    Some(Helper {
        owner: label.owner,
        name: label.name,
        parameters,
        returned,
    })
}

impl<'u> HelperTable<'u> {
    pub fn of(units: &'u [Unit]) -> HelperTable<'u> {
        let mut table = FxHashMap::default();
        for unit in units {
            let labelled = label_of(&unit.name).filter(|_| unit.tree.is("function"));
            let Some(label) = labelled else { continue };
            let key = (unit.file.as_str(), label.name, unit.tree.child(1).children.len());
            table
                .entry(key)
                .and_modify(|known| *known = None)
                .or_insert_with(|| helper_of(unit));
        }
        HelperTable(table)
    }
}

struct Scope<'h, 'u> {
    table: &'h HelperTable<'u>,
    file: &'h str,
    owner: Option<&'h str>,
    shadowed: Names,
}

fn called_name(callee: &Node) -> Option<&str> {
    if callee.is_name("free") {
        return callee.text.as_deref().filter(|text| is_word(text));
    }
    let on_this = callee.is("member") && callee.children.first().is_some_and(|owner| owner.is("this"));
    callee.value.as_deref().filter(|_| on_this)
}

fn is_simple(argument: &Tree) -> bool {
    argument.is_bound() || argument.is("literal") || argument.is("this")
}

impl Helper<'_> {
    /// Whether the callee names this helper: plainly, or with the owner it belongs to.
    fn is_reached_by(&self, callee: &Node, owner: Option<&str>) -> bool {
        if callee.is("member") {
            return owner == Some(self.owner);
        }
        let Some(value) = callee.value.as_deref() else {
            return false;
        };
        if value == self.name && (self.owner.is_empty() || owner == Some(self.owner)) {
            return true;
        }
        let head = value
            .strip_suffix("()")
            .unwrap_or(value)
            .strip_suffix(self.name)
            .and_then(|head| head.strip_suffix('#'))
            .and_then(|head| head.strip_suffix(self.owner));
        head.is_some_and(|head| self.owner.is_empty() || head.is_empty() || head.ends_with('.'))
    }
}

impl Scope<'_, '_> {
    fn helper<'s>(&'s self, node: &'s Node) -> Option<&'s Helper<'s>> {
        if !node.is("call") {
            return None;
        }
        let (callee, arguments) = node.children.split_first()?;
        let helper = self
            .table
            .0
            .get(&(self.file, called_name(callee)?, arguments.len()))?
            .as_ref()?;
        (helper.is_reached_by(callee, self.owner) && arguments.iter().all(is_simple)).then_some(helper)
    }

    /// The call as the test of the helper it calls, in the place and with the text of the call.
    fn expanded(&self, call: &Node) -> Option<Node> {
        if self.shadowed.contains(call.first().text.as_deref().unwrap_or("")) {
            return None;
        }
        let helper = self.helper(call)?;
        let arguments = &call.children[1..];
        let inner = rebuilt(helper.returned, &mut |node, children| {
            if !node.is_bound() {
                return Arc::new(Node {
                    via_helper: true,
                    ..node.with(children)
                });
            }
            let mut names = helper.parameters.iter();
            let at = names.rposition(|name| Some(name) == node.value.as_ref());
            arguments[at.expect("a helper reads only its parameters")].clone()
        });
        Some(Node {
            via_helper: false,
            helper: Some(Arc::new(NamedTest {
                name: helper.name.to_string(),
                text: written(helper.returned.text.as_ref()).to_string(),
            })),
            text: call.text.clone(),
            start: call.start,
            end: call.end,
            ..Node::clone(&inner)
        })
    }

    fn with_calls_expanded(&self, root: &Tree) -> Tree {
        rebuilt(root, &mut |node, children| {
            let built = node.with(children);
            let expanded = built.is("call").then(|| self.expanded(&built)).flatten();
            Arc::new(expanded.unwrap_or(built))
        })
    }

    /// The call as a test without effects that calls no further helper.
    fn read(&self, call: &Node) -> Option<Node> {
        let first = self.expanded(call)?;
        let helper = first.helper.clone();
        let deeper = self.with_calls_expanded(&Arc::new(first));
        if any(&deeper, &|node| self.helper(node).is_some()) {
            return None;
        }
        let is_pure = term_of(&deeper, &TermScope::plain()).is_some_and(|term| is_side_effect_free(&term, false));
        is_pure.then(|| Node {
            helper,
            ..Node::clone(&deeper)
        })
    }
}

pub fn with_predicates(unit: &Unit, table: &HelperTable) -> Tree {
    let scope = Scope {
        table,
        file: &unit.file,
        owner: label_of(&unit.name).map(|label| label.owner),
        shadowed: shadowed_names(&unit.tree),
    };
    rebuilt(&unit.tree, &mut |node, children| {
        let built = node.with(children);
        let read = built.is("call").then(|| scope.read(&built)).flatten();
        Arc::new(read.unwrap_or(built))
    })
}
