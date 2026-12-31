//! `result-slip`: comparisons that misread the result of a call: a sign with a number other than 0, or a search whose
//! match at position 0 is missed.
use super::Slip;
use crate::conditions::node::{Node, Tree, any, each, written};
use crate::conditions::reading::types::{Types, base_name, declared_types, kind_of};
use crate::conditions::unit::{Language, Unit};
use crate::near::findings::literals::js_parse;
use regex::Regex;
use std::sync::LazyLock;

const SEARCHES: [&str; 2] = ["indexOf", "lastIndexOf"];
const PYTHON_SEARCHES: [&str; 2] = ["find", "rfind"];
const GO_SEARCHES: [&str; 9] = [
    "Index",
    "IndexByte",
    "IndexRune",
    "IndexAny",
    "IndexFunc",
    "LastIndex",
    "LastIndexByte",
    "LastIndexAny",
    "LastIndexFunc",
];
const GO_PACKAGES: [&str; 3] = ["strings", "bytes", "slices"];
/// The lookups that read the first element when they are given 0, and those that always do.
const LOOKUPS: [&str; 3] = ["get", "at", "charAt"];
const FIRST_ELEMENTS: [&str; 4] = ["getFirst", "first", "firstOrNull", "peekFirst"];
static COMPARATOR_FUNCTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\([^(),]*,[^()]*\)[\s\u{feff}]*=>[\s\u{feff}]*number$").expect("a valid pattern"));

/// A call compared with a number, as if the call stood on the left.
struct Relation {
    node: Tree,
    call: Tree,
    operator: &'static str,
    number: f64,
}

struct Reader<'u> {
    unit: &'u Unit,
    types: Types,
}

fn number_of(node: &Tree) -> Option<f64> {
    let mut base = node;
    let mut is_negated = false;
    while base.is("unary") && base.value_is("-") {
        base = base.children.first()?;
        is_negated = !is_negated;
    }
    if !base.is_literal("number") {
        return None;
    }
    let digits = written(base.value.as_ref());
    let digits = digits.strip_suffix(['l', 'L', 'f', 'F', 'd', 'D']).unwrap_or(digits);
    let value = if digits.trim().is_empty() {
        f64::NAN
    } else {
        js_parse(digits)
    };
    let value = if is_negated { -value } else { value };
    value.is_finite().then_some(value)
}

fn operator_of(node: &Node) -> Option<&'static str> {
    let operators = ["==", "!=", "===", "!==", "<", "<=", ">", ">="];
    operators.into_iter().find(|operator| node.value_is(operator))
}

fn flipped(operator: &'static str) -> &'static str {
    match operator {
        "<" => ">",
        "<=" => ">=",
        ">" => "<",
        ">=" => "<=",
        other => other,
    }
}

fn relation_of(node: &Tree) -> Option<Relation> {
    let operator = operator_of(node).filter(|_| node.is("binary"))?;
    let (left, right) = (node.children.first()?, node.children.get(1)?);
    let (call, other, operator) = if left.is("call") {
        (left, right, operator)
    } else {
        (right, left, flipped(operator))
    };
    let number = number_of(other).filter(|_| call.is("call"))?;
    Some(Relation {
        node: node.clone(),
        call: call.clone(),
        operator,
        number,
    })
}

fn relations_in(tree: &Tree) -> Vec<Relation> {
    let mut found = Vec::new();
    each(tree, &mut |node| found.extend(relation_of(node)));
    found
}

fn method_of(call: &Node) -> &str {
    let callee = call
        .children
        .first()
        .filter(|callee| callee.is("member") || callee.is("name"));
    let name = callee.map_or("", |callee| written(callee.text.as_ref().or(callee.value.as_ref())));
    name.rsplit('.').next().unwrap_or(name)
}

fn is_method_call(call: &Node) -> bool {
    call.children.first().is_some_and(|callee| callee.is("member"))
}

fn receiver_of(call: &Node) -> Option<&Tree> {
    call.children.first()?.children.first()
}

/// Whether the comparison only makes sense for a result that is -1, 0 or 1.
fn asks_beyond_sign(relation: &Relation) -> bool {
    let number = relation.number;
    match relation.operator {
        ">" => number >= 1.0,
        ">=" => number >= 2.0,
        "<" => number <= -1.0,
        "<=" => number <= -2.0,
        _ => number != 0.0,
    }
}

fn misses_first(relation: &Relation) -> bool {
    match relation.operator {
        ">" | "<=" => relation.number == 0.0,
        ">=" | "<" => relation.number == 1.0,
        _ => false,
    }
}

fn is_zero(node: Option<&Tree>) -> bool {
    node.is_some_and(|node| node.is("literal") && node.value.as_deref().is_some_and(|value| js_parse(value) == 0.0))
}

fn reads_first(node: &Node) -> bool {
    if node.is("index") {
        return is_zero(node.children.get(1));
    }
    if !(node.is("call") && is_method_call(node)) {
        return false;
    }
    let name = written(node.first().value.as_ref());
    let argument = node.children.get(1);
    (LOOKUPS.contains(&name) && is_zero(argument)) || (FIRST_ELEMENTS.contains(&name) && argument.is_none())
}

/// Whether the code looks at the first element, or at the same search being 0.
fn handles_first(tree: &Tree, call: &Node) -> bool {
    any(tree, &|node| {
        let is_same = |child: &Tree| child.is("call") && child.text == call.text;
        reads_first(node)
            || (node.is("binary")
                && node.value_in(&["==", "==="])
                && node.children.iter().any(is_same)
                && node.children.iter().any(|child| number_of(child) == Some(0.0)))
    })
}

impl Reader<'_> {
    fn type_of(&self, node: Option<&Tree>) -> Option<&str> {
        let node = node.filter(|node| node.is("name"))?;
        self.types.get(node.value.as_ref()?).map(|text| &**text)
    }

    /// Whether the call is of a value declared as `(a, b) => number` that is named like a comparison.
    fn is_typed_comparator(&self, call: &Node) -> bool {
        let callee = call.children.first();
        let is_comparator = |text: &str| COMPARATOR_FUNCTION.is_match(text);
        self.type_of(callee).is_some_and(is_comparator)
            && callee.is_some_and(|callee| {
                let name = written(callee.value.as_ref()).to_ascii_lowercase();
                name.contains("compar") || name.contains("cmp")
            })
    }

    fn is_library_comparison(&self, call: &Node) -> bool {
        let is_member = is_method_call(call);
        if self.unit.language == Language::Other && !is_member {
            return self.is_typed_comparator(call);
        }
        match method_of(call) {
            "compareValues" => true,
            "compare" => {
                let of = self.type_of(receiver_of(call)).filter(|text| !text.ends_with("[]"));
                is_member && of.is_some_and(|text| matches!(base_name(text), "Comparator" | "Collator"))
            }
            _ => is_member,
        }
    }

    fn gives_a_sign(&self, call: &Node) -> bool {
        let method = method_of(call);
        match self.unit.language {
            Language::Kotlin => matches!(method, "compareTo" | "compare" | "compareValues"),
            Language::Other => matches!(method, "localeCompare" | "compare") || self.is_typed_comparator(call),
            _ => false,
        }
    }

    fn sign_slip(&self, relation: &Relation) -> Option<Slip> {
        let call = &relation.call;
        if !(self.gives_a_sign(call) && asks_beyond_sign(relation) && self.is_library_comparison(call)) {
            return None;
        }
        let method = method_of(call);
        Some(Slip {
            subject: format!(
                "`{}` compares a sign-only result with a value other than 0: `{method}` may return any positive or \
                 negative number",
                relation.node.or_text(method)
            ),
            node: relation.node.clone(),
            fix: "Compare the result with 0 (`< 0`, `== 0`, `> 0`).",
        })
    }

    fn is_search(&self, call: &Node) -> bool {
        let names: &[&str] = match self.unit.language {
            Language::Python => &PYTHON_SEARCHES,
            Language::Go => &GO_SEARCHES,
            _ => &SEARCHES,
        };
        if !names.contains(&method_of(call)) || !is_method_call(call) {
            return false;
        }
        let receiver = receiver_of(call);
        match self.unit.language {
            Language::Go => receiver.is_some_and(|owner| owner.is("name") && owner.value_in(&GO_PACKAGES)),
            Language::Java => self
                .type_of(receiver)
                .is_some_and(|text| kind_of(text, None).is_collection()),
            _ => true,
        }
    }

    fn search_slip(&self, relation: &Relation) -> Option<Slip> {
        let call = &relation.call;
        if !(misses_first(relation) && self.is_search(call)) || handles_first(&self.unit.tree, call) {
            return None;
        }
        let method = method_of(call);
        Some(Slip {
            subject: format!(
                "`{}` misses a match at position 0, because `{method}` returns 0 for it and -1 for none",
                relation.node.or_text(method)
            ),
            node: relation.node.clone(),
            fix: "Test `>= 0` (or `!= -1`), or use a containment check (`contains`, `includes`, `in`).",
        })
    }
}

pub fn result_slips(unit: &Unit) -> Vec<Slip> {
    let relations = relations_in(&unit.tree);
    if relations.is_empty() {
        return Vec::new();
    }
    let reader = Reader {
        unit,
        types: declared_types(&unit.tree),
    };
    let signs = relations.iter().filter_map(|relation| reader.sign_slip(relation));
    let searches = relations.iter().filter_map(|relation| reader.search_slip(relation));
    signs.chain(searches).collect()
}
