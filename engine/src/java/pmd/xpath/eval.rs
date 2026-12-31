//! Evaluates XPath expressions over the PMD-shaped tree of one file.
mod axes;
pub mod by_attribute;
mod calls;
mod conditions;
mod expressions;
mod operators;

pub use conditions::nodes_only;

use super::parse::Cmp;
use super::value::{Item, Seq, Xml, real_text};
use crate::engine::source::SourceFile;
use crate::java::pmd::tree::{PmdTree, Value};
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Focus<'f> {
    pub item: Option<&'f Item>,
    pub position: usize,
    pub size: usize,
}

impl<'f> Focus<'f> {
    /// The focus on each item of a sequence in turn.
    pub fn each(items: &'f [Item]) -> impl Iterator<Item = Self> {
        items.iter().enumerate().map(|(index, item)| Focus {
            item: Some(item),
            position: index + 1,
            size: items.len(),
        })
    }

    /// The focus on one item alone.
    pub fn on(item: &'f Item) -> Focus<'f> {
        Focus {
            item: Some(item),
            position: 1,
            size: 1,
        }
    }
}

pub const NOWHERE: Focus<'static> = Focus {
    item: None,
    position: 0,
    size: 0,
};

pub struct Machine<'a, 't> {
    pub tree: &'a PmdTree<'t>,
    pub file: &'a SourceFile,
    pub resolver: &'a Resolver<'a>,
    /// The first thing that went wrong while evaluating, if anything did.
    pub trouble: RefCell<Option<String>>,
    pub types: RefCell<FxHashMap<u32, Option<Rc<Type>>>>,
    pub calls: RefCell<HashMap<u32, Option<std::rc::Rc<super::library::CallFacts>>>>,
    /// A resolver that keeps type variables, made when typeIsExactly first needs to tell a variable from its bound.
    pub symbolic: std::cell::OnceCell<Resolver<'a>>,
    /// A resolver that keeps bounded wildcards, made when a rule first asks for a captured one.
    pub wildcards: std::cell::OnceCell<Resolver<'a>>,
    /// The attributes asked for while a vouched rule (or a recording) runs; `None` the rest of the time.
    pub seen: RefCell<Option<Seen>>,
    /// The context facts of the file (`facts/units/mod.rs`), built when a rule first asks for one.
    pub context: std::cell::OnceCell<super::facts::FileContext>,
    /// The children of large nodes by an attribute, for `likely`.
    pub children_by_attribute: by_attribute::Kept,
}

/// What a query asked of the attribute axis: each (node name, attribute name) pair, and whether it took
/// every attribute (`@*`, `@node()`), which no vouched set can cover.
#[derive(Default)]
pub struct Seen {
    pub pairs: std::collections::BTreeSet<(&'static str, Arc<str>)>,
    pub wild: bool,
    /// The first regular expression the machine reads differently from XPath, or not at all (see `vouched::regex_outside`).
    pub regex: Option<String>,
}

fn sorted(items: &[Item]) -> bool {
    items.windows(2).all(|pair| pair[0].rank() < pair[1].rank())
}

/// Nodes in document order, each once.
pub fn in_order(mut items: Vec<Item>) -> Vec<Item> {
    if items.len() > 1 && !sorted(&items) && items.iter().all(|item| !matches!(item, Item::Xml(_))) {
        items.sort_by_key(Item::rank);
        items.dedup_by_key(|item| item.rank());
    }
    items
}

impl<'a, 't> Machine<'a, 't> {
    pub fn new(tree: &'a PmdTree<'t>, file: &'a SourceFile, resolver: &'a Resolver<'a>) -> Machine<'a, 't> {
        Machine {
            tree,
            file,
            resolver,
            trouble: RefCell::new(None),
            types: RefCell::default(),
            calls: RefCell::new(HashMap::new()),
            symbolic: std::cell::OnceCell::new(),
            wildcards: std::cell::OnceCell::new(),
            seen: RefCell::new(None),
            context: std::cell::OnceCell::new(),
            children_by_attribute: by_attribute::Kept::default(),
        }
    }

    pub fn fail(&self, message: impl FnOnce() -> String) -> Seq {
        let mut trouble = self.trouble.borrow_mut();
        if trouble.is_none() {
            *trouble = Some(message());
        }
        Seq::Empty
    }

    fn attribute(&self, id: u32, key: &str) -> Vec<Item> {
        match self.tree.attribute(self.file, id, key) {
            Some(Value::Text(text)) => vec![Item::Text(text)],
            Some(Value::Flag(flag)) => vec![Item::Flag(flag)],
            Some(Value::Whole(whole)) => vec![Item::Whole(whole)],
            Some(Value::Real(real)) => vec![Item::Real(real)],
            Some(Value::List(list)) => list.iter().map(|entry| Item::text(entry)).collect(),
            None => Vec::new(),
        }
    }

    /// The atomic values of a sequence: attributes give their value, other nodes their text.
    pub fn atoms(&self, seq: &Seq) -> Vec<Item> {
        let mut out = Vec::with_capacity(seq.len());
        for item in seq.items() {
            match item {
                Item::Attr(id, key) => out.extend(self.attribute(*id, key)),
                Item::Node(id) => out.push(match self.tree.attribute(self.file, *id, "Image") {
                    Some(Value::Text(text)) => Item::Text(text),
                    _ => Item::text(""),
                }),
                Item::Doc => out.push(Item::text("")),
                Item::Xml(xml) => out.push(Item::text(&xml.text)),
                Item::Array(members) => members.iter().for_each(|member| out.extend(self.atoms(member))),
                Item::Function(_) | Item::Map(_) => {}
                other => out.push(other.clone()),
            }
        }
        out
    }

    pub fn string_of(&self, item: &Item) -> String {
        match item {
            Item::Text(text) => text.to_string(),
            Item::Flag(flag) => flag.to_string(),
            Item::Whole(whole) => whole.to_string(),
            Item::Real(real) => real_text(*real),
            Item::Attr(id, key) if let Some(Value::Text(text)) = self.tree.attribute(self.file, *id, key) => {
                text.to_string()
            }
            Item::Attr(..) | Item::Node(_) | Item::Doc | Item::Xml(_) | Item::Array(_) => {
                let atoms = self.atoms(&Seq::One(item.clone()));
                atoms
                    .iter()
                    .map(|atom| self.string_of(atom))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
            Item::Function(_) | Item::Map(_) => String::new(),
        }
    }

    /// The string value of the first item, shared with the tree or the query where it is one of their texts.
    pub fn words(&self, seq: &Seq) -> Arc<str> {
        match seq.items().first() {
            Some(Item::Text(text)) => text.clone(),
            Some(Item::Attr(id, key)) if let Some(Value::Text(text)) = self.tree.attribute(self.file, *id, key) => text,
            Some(other) => Arc::from(self.string_of(other)),
            None => Arc::from(""),
        }
    }

    /// The string value of the first item; empty for nothing.
    pub fn string(&self, seq: &Seq) -> String {
        seq.items().first().map_or_default(|item| self.string_of(item))
    }

    pub fn number_of(&self, item: &Item) -> f64 {
        match item {
            Item::Whole(whole) => *whole as f64,
            Item::Real(real) => *real,
            Item::Flag(flag) => f64::from(u8::from(*flag)),
            Item::Text(text) => written_number(text).unwrap_or(f64::NAN),
            other => match self.atoms(&Seq::One(other.clone())).first() {
                Some(atom) if !atom.is_node() => self.number_of(atom),
                _ => f64::NAN,
            },
        }
    }

    pub fn truth(&self, seq: &Seq) -> bool {
        match seq.items() {
            [] => false,
            [first, ..] if first.is_node() => true,
            [Item::Flag(flag)] => *flag,
            [Item::Text(text)] => !text.is_empty(),
            [Item::Whole(whole)] => *whole != 0,
            [Item::Real(real)] => *real != 0.0 && !real.is_nan(),
            _ => {
                self.fail(|| "a sequence of several values has no boolean value".to_string());
                true
            }
        }
    }

    pub fn compare(&self, left: &Item, right: &Item) -> Option<Ordering> {
        match (left, right) {
            (Item::Whole(a), Item::Whole(b)) => Some(a.cmp(b)),
            (Item::Whole(_) | Item::Real(_), Item::Whole(_) | Item::Real(_)) => {
                self.number_of(left).partial_cmp(&self.number_of(right))
            }
            (Item::Text(a), Item::Text(b)) => Some(a.as_ref().cmp(b.as_ref())),
            (Item::Flag(a), Item::Flag(b)) => Some(a.cmp(b)),
            _ => None,
        }
    }

    pub fn holds(&self, cmp: Cmp, left: &Item, right: &Item) -> bool {
        let Some(order) = self.compare(left, right) else {
            if !(left.is_number() && right.is_number()) {
                self.fail(|| {
                    format!(
                        "cannot compare {} with {}",
                        Self::kind_name(left),
                        Self::kind_name(right)
                    )
                });
            }
            return cmp == Cmp::Ne;
        };
        match cmp {
            Cmp::Eq => order == Ordering::Equal,
            Cmp::Ne => order != Ordering::Equal,
            Cmp::Lt => order == Ordering::Less,
            Cmp::Le => order != Ordering::Greater,
            Cmp::Gt => order == Ordering::Greater,
            Cmp::Ge => order != Ordering::Less,
        }
    }

    fn kind_name(item: &Item) -> &'static str {
        match item {
            Item::Text(_) => "a string",
            Item::Flag(_) => "a boolean",
            Item::Whole(_) | Item::Real(_) => "a number",
            Item::Function(_) | Item::Map(_) | Item::Array(_) => "a function",
            _ => "a node",
        }
    }

    pub fn same(&self, left: &Item, right: &Item) -> bool {
        self.compare(left, right) == Some(Ordering::Equal)
    }

    pub fn xml(name: &'static str, text: &str, number: Option<i64>, children: Vec<Arc<Xml>>) -> Arc<Xml> {
        Arc::new(Xml {
            name,
            text: text.to_string(),
            number,
            children,
        })
    }
}

/// A number written as XPath reads one: decimal or exponent notation, `INF`, `-INF` or `NaN`; anything else is not one.
pub fn written_number(text: &str) -> Option<f64> {
    let text = text.trim_matches([' ', '\t', '\n', '\r']);
    match text {
        "INF" | "+INF" => return Some(f64::INFINITY),
        "-INF" => return Some(f64::NEG_INFINITY),
        "NaN" => return Some(f64::NAN),
        _ => {}
    }
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty()
        || !digits
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
    {
        return None;
    }
    text.parse().ok()
}
