//! The trees of functions with the calls to small helpers of the same file replaced by what the helper returns, so
//! that a function and its copy that calls a helper compare as equal.
use super::tree::{Node, Text, Tree, contains, with_children};
use std::collections::HashMap;
use std::sync::Arc;

const INLINE_DEPTH: usize = 2;
const CLOSED_OVER: [&str; 5] = ["assign", "update", "lambda", "declare", "this"];

/// What the inliner reads of a function.
pub struct Labelled<'u> {
    pub file: &'u str,
    pub name: &'u str,
    pub is_final: bool,
    pub tree: &'u Tree,
}

#[derive(Debug, PartialEq)]
pub struct Label<'l> {
    pub owner: &'l str,
    pub name: &'l str,
    pub repeated: bool,
}

struct Helper<'u> {
    owner: &'u str,
    name: &'u str,
    parameters: Vec<Text>,
    statements: &'u [Tree],
}

/// The helpers of every file by file, name and number of parameters; `None` where two functions share them, or where
/// the only one is no helper.
pub struct Helpers<'u>(HashMap<(&'u str, &'u str, usize), Option<Helper<'u>>>);

struct Scope<'h, 'u> {
    helpers: &'h Helpers<'u>,
    file: &'h str,
    owner: Option<&'h str>,
}

struct Call<'n> {
    helper: &'n Helper<'n>,
    arguments: &'n [Tree],
}

pub fn is_word(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$'))
}

fn without_repeat(label: &str) -> (&str, bool) {
    let head = label.trim_end_matches(|character: char| character.is_ascii_digit());
    match head.strip_suffix('#') {
        Some(first) if head.len() < label.len() => (first, true),
        _ => (label, false),
    }
}

/// The owner and name a function's label opens with, or nothing for a label that is no plain name.
pub fn label_of(label: &str) -> Option<Label<'_>> {
    let (label, repeated) = without_repeat(label);
    let base = match label.strip_suffix(')') {
        Some(open) => {
            let (base, arguments) = open.rsplit_once('(')?;
            (!arguments.contains(')')).then_some(base)?
        }
        None => label,
    };
    let (owner, name) = base.rsplit_once('.').unwrap_or(("", base));
    let is_owned = base.len() == name.len() || !owner.is_empty();
    let parts = owner.split('.').all(|part| part.is_empty() || is_word(part));
    (is_owned && parts && is_word(name)).then_some(Label { owner, name, repeated })
}

fn is_value_jump(statement: &Tree) -> bool {
    statement.is("throw") || (statement.is("return") && !statement.child(0).is("none"))
}

fn is_guard(statement: &Tree) -> bool {
    statement.is("if") && statement.child(2).is("none") && {
        let then = statement.child(1);
        then.is("block") && matches!(&then.children[..], [only] if is_value_jump(only))
    }
}

fn returns_after_guards(statements: &[Tree]) -> bool {
    statements
        .split_last()
        .is_some_and(|(last, guards)| last.is("return") && is_value_jump(last) && guards.iter().all(is_guard))
}

fn helper_of<'u>(label: &Label<'u>, tree: &'u Tree) -> Option<Helper<'u>> {
    let mut parameters = Vec::new();
    for parameter in &tree.child(1).children {
        let name = parameter.children.get(1).filter(|name| name.is_bound())?;
        parameters.push(name.value.clone()?);
    }
    let block = tree.children.get(2).filter(|body| body.is("block"))?;
    let closes_over = |node: &Tree| {
        CLOSED_OVER.contains(&&*node.kind)
            || (node.is_bound() && !node.value.as_ref().is_some_and(|value| parameters.contains(value)))
    };
    let reads_only = !block
        .children
        .iter()
        .any(|statement| contains(statement, &closes_over, &|_| false));
    (returns_after_guards(&block.children) && reads_only).then(|| Helper {
        owner: label.owner,
        name: label.name,
        parameters,
        statements: &block.children,
    })
}

impl<'u> Helpers<'u> {
    pub fn of(functions: impl Iterator<Item = Labelled<'u>>) -> Helpers<'u> {
        let mut found = HashMap::new();
        for function in functions {
            let Some(label) = label_of(function.name) else { continue };
            let key = (function.file, label.name, function.tree.child(1).children.len());
            let helper = (function.is_final && !label.repeated)
                .then(|| helper_of(&label, function.tree))
                .flatten();
            found.entry(key).and_modify(|known| *known = None).or_insert(helper);
        }
        Helpers(found)
    }

    /// The tree of a function with its calls to helpers replaced, or `None` when it calls none.
    pub fn inlined(&self, function: &Labelled) -> Option<Tree> {
        let scope = Scope {
            helpers: self,
            file: function.file,
            owner: label_of(function.name).map(|label| label.owner),
        };
        let mut current = None;
        for _ in 0..INLINE_DEPTH {
            let next = scope.step(current.as_ref().unwrap_or(function.tree));
            if next.is_none() {
                break;
            }
            current = next;
        }
        current
    }
}

impl Helper<'_> {
    fn is_expression(&self) -> bool {
        matches!(self.statements, [only] if only.is("return"))
    }
}

fn called_name(callee: &Node) -> Option<&str> {
    if callee.is("name") && callee.binding.as_deref() == Some("free") {
        return callee.text.as_deref().filter(|text| is_word(text));
    }
    let on_this = callee.is("member") && callee.children.first().is_some_and(|owner| owner.is("this"));
    on_this.then_some(callee.value.as_deref()).flatten()
}

fn reaches(callee: &Node, helper: &Helper, owner: Option<&str>) -> bool {
    if callee.is("member") {
        return owner == Some(helper.owner);
    }
    let Some(value) = callee.value.as_deref() else {
        return false;
    };
    if value == helper.name && (helper.owner.is_empty() || owner == Some(helper.owner)) {
        return true;
    }
    let ends = |tail: &str| {
        let head = value
            .strip_suffix(tail)
            .and_then(|head| head.strip_suffix(helper.name))
            .and_then(|head| head.strip_suffix('#'))
            .and_then(|head| head.strip_suffix(helper.owner));
        head.is_some_and(|head| helper.owner.is_empty() || head.is_empty() || head.ends_with('.'))
    };
    ends("") || ends("()")
}

fn is_simple(argument: &Tree) -> bool {
    argument.is_bound() || argument.is("literal") || argument.is("this")
}

/// The part of a helper with the call's arguments for its parameters, all on the lines of the call.
fn substituted(node: &Tree, call: &Call, site: &Node) -> Tree {
    if node.is_bound() {
        let place = call
            .helper
            .parameters
            .iter()
            .rposition(|parameter| Some(parameter) == node.value.as_ref());
        return call.arguments[place.expect("a helper reads only its parameters")].clone();
    }
    let children = node
        .children
        .iter()
        .map(|child| substituted(child, call, site))
        .collect();
    Arc::new(Node {
        children,
        start: site.start,
        end: site.end,
        ..Node::clone(node)
    })
}

impl Scope<'_, '_> {
    fn called<'n>(&'n self, node: &'n Tree) -> Option<Call<'n>> {
        if !node.is("call") {
            return None;
        }
        let (callee, arguments) = node.children.split_first()?;
        let key = (self.file, called_name(callee)?, arguments.len());
        let helper = self.helpers.0.get(&key)?.as_ref()?;
        (reaches(callee, helper, self.owner) && arguments.iter().all(is_simple)).then_some(Call { helper, arguments })
    }

    fn spliced(&self, statement: &Tree) -> Option<Vec<Tree>> {
        let returned = statement.is("return").then(|| statement.child(0))?;
        let call = self.called(returned).filter(|call| !call.helper.is_expression())?;
        let parts = call.helper.statements.iter();
        Some(parts.map(|part| substituted(part, &call, statement)).collect())
    }

    /// The tree with every call to a helper replaced once, or `None` when nothing is replaced.
    fn step(&self, node: &Tree) -> Option<Tree> {
        let steps: Vec<Option<Tree>> = node.children.iter().map(|child| self.step(child)).collect();
        let built = steps.iter().any(Option::is_some).then(|| {
            let kept = steps.into_iter().zip(&node.children);
            with_children(
                node,
                kept.map(|(step, child)| step.unwrap_or_else(|| child.clone()))
                    .collect(),
            )
        });
        let current = built.as_ref().unwrap_or(node);
        if node.is("block") {
            let parts: Vec<Option<Vec<Tree>>> = current.children.iter().map(|child| self.spliced(child)).collect();
            if parts.iter().all(Option::is_none) {
                return built;
            }
            let kept = parts.into_iter().zip(&current.children);
            let children = kept.flat_map(|(part, child)| part.unwrap_or_else(|| vec![child.clone()]));
            return Some(with_children(node, children.collect()));
        }
        let replaced = self
            .called(current)
            .filter(|call| call.helper.is_expression())
            .map(|call| substituted(call.helper.statements[0].child(0), &call, node));
        replaced.or(built)
    }
}

#[cfg(test)]
mod tests {
    use super::{Label, label_of};

    fn named(owner: &'static str, name: &'static str, repeated: bool) -> Option<Label<'static>> {
        Some(Label { owner, name, repeated })
    }

    #[test]
    fn a_label_is_an_owner_and_a_name_without_its_arguments_and_repeat() {
        assert_eq!(label_of("total"), named("", "total", false));
        assert_eq!(label_of("Box.total(int, int)#2"), named("Box", "total", true));
        assert_eq!(label_of("a..b"), named("a.", "b", false));
        for label in [
            "",
            ".total",
            "it(\"adds\") {",
            "a b",
            "total#",
            "f(g(x))",
            "Box.",
            "f()()",
        ] {
            assert_eq!(label_of(label), None, "{label}");
        }
    }
}
