//! The terms of `no-decided-condition` while they are built: each keeps the range of the syntax it came from and
//! the helper a call was read through, so the type checker's answers about a node can be put on its term.
use crate::typescript::rules::logic_terms::{Term, ValueModel, estree, key};
use crate::typescript::rules::support::view::Node;
use std::fmt::Write as _;
use std::rc::Rc;

pub type Range = (u32, u32);

/// A same-file function whose call a term stands for: its name and the text of the expression it returns.
#[derive(Clone, Debug)]
pub struct Helper {
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Built {
    /// The kind, value and flags, without children.
    pub head: Term,
    pub children: Vec<Built>,
    pub range: Option<Range>,
    pub helper: Option<Rc<Helper>>,
}

impl Built {
    pub fn new(kind: &'static str, value: Option<&str>, children: Vec<Built>) -> Built {
        Built {
            head: Term::new(kind, value, Vec::new()),
            children,
            range: None,
            helper: None,
        }
    }

    pub fn kind(&self) -> &'static str {
        self.head.kind
    }

    pub fn value(&self) -> Option<&str> {
        self.head.value()
    }

    pub fn with_range(mut self, range: Option<Range>) -> Built {
        self.range = range;
        self
    }

    pub fn with_children(&self, children: Vec<Built>) -> Built {
        Built {
            head: self.head.clone(),
            children,
            range: self.range,
            helper: self.helper.clone(),
        }
    }

    /// The term the solver reads.
    pub fn term(&self) -> Term {
        let mut term = self.head.clone();
        term.children = self.children.iter().map(Built::term).collect();
        term
    }

    pub fn key(&self) -> String {
        key(&self.term())
    }

    pub fn is_comparison(&self) -> bool {
        self.kind() == "binary" && matches!(self.value(), Some("<" | "<=" | ">" | ">="))
    }
}

/// `not` of `shared/logic/terms.mts`: the negation keeps the range of its operand.
pub fn not(operand: Built) -> Built {
    let range = operand.range;
    Built::new("unary", Some("!"), vec![operand]).with_range(range)
}

/// `foldTerm` that rebuilds: `rebuild` gets each node with its children already rebuilt.
pub fn rebuilt(root: &Built, rebuild: &mut dyn FnMut(&Built, Vec<Built>) -> Built) -> Built {
    let children = root.children.iter().map(|child| rebuilt(child, rebuild)).collect();
    rebuild(root, children)
}

/// Whether any node of the term passes the test.
pub fn any(root: &Built, test: &dyn Fn(&Built) -> bool) -> bool {
    test(root) || root.children.iter().any(|child| any(child, test))
}

/// `toTerm` of `analysis/logic/estree-terms.mts`, each term with the range of its node.
pub fn to_built(node: Node, source: &str) -> Built {
    let parts = estree::parts(node);
    if estree::is_transparent(node) {
        return match parts.first() {
            Some(inner) => to_built(*inner, source),
            None => Built {
                head: estree::shape(node, source),
                children: Vec::new(),
                range: None,
                helper: None,
            },
        };
    }
    let children = parts.into_iter().map(|part| to_built(part, source)).collect();
    Built {
        head: estree::shape(node, source),
        children,
        range: Some((node.start(), node.end())),
        helper: None,
    }
}

/// `modelReason`: the reason of the first bounded value model, children before their parent.
pub fn model_reason(root: &Built) -> Option<&'static str> {
    if let Some(found) = root.children.iter().find_map(model_reason) {
        return Some(found);
    }
    match root.head.model? {
        ValueModel::Size => Some("a size or length is a whole number, never negative"),
        ValueModel::Index => Some("an index search returns -1 or a position"),
        ValueModel::Absolute => Some("an absolute value is never negative"),
        ValueModel::Random => Some("a random number is at least 0 and below 1"),
        ValueModel::Stable => None,
    }
}

pub fn has_models(root: &Built) -> bool {
    model_reason(root).is_some()
}

fn helpers_in<'b>(root: &'b Built, found: &mut Vec<&'b Helper>) {
    if let Some(helper) = &root.helper {
        found.push(helper);
    }
    for child in &root.children {
        helpers_in(child, found);
    }
}

/// `helperNote`: names each helper the terms were read through, once.
pub fn helper_note(terms: &[&Built]) -> String {
    let mut found = Vec::new();
    for root in terms {
        helpers_in(root, &mut found);
    }
    let mut seen: Vec<&str> = Vec::new();
    let mut note = String::new();
    for helper in found {
        if !seen.contains(&helper.name.as_str()) {
            seen.push(&helper.name);
            let _ = write!(note, ", and `{}` tests `{}`", helper.name, helper.text);
        }
    }
    note
}
