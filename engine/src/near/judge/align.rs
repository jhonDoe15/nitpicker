//! Lays two trees over each other: how many nodes they share, and which values and types differ. It stops at the first
//! difference that no parameter can stand for, since neither verdict accepts one.
use super::meaning::{is_unlike, same_meaning};
use super::place::Side;
use crate::near::keys::{EXACT, OWN, key_of};
use crate::near::tree::{Node, Text, Tree, contains};
use std::collections::HashMap;

pub const MAX_PARAMETERS: usize = 4;
const MAX_LIST_CELLS: usize = 4_000_000;

/// The trees differ in a way that no parameter can stand for.
pub struct Apart;

type Aligned = Result<(), Apart>;

#[derive(Clone, Copy, Default)]
struct Context {
    write: bool,
    is_type: bool,
    callee: bool,
}

impl Context {
    fn of_child(node: &Node, at: usize) -> Self {
        let is_pattern_holder = matches!(node.value.as_deref(), Some("let_condition" | "match_pattern"));
        Self {
            write: match &*node.kind {
                "declare" | "parameter" | "foreach" => at == 1,
                "assign" | "update" => at == 0,
                "expression" => is_pattern_holder && at == 0,
                _ => false,
            },
            is_type: at == 0 && matches!(&*node.kind, "function" | "parameter" | "declare" | "foreach"),
            callee: at == 0 && node.is("call"),
        }
    }
}

pub struct Alignment<'s> {
    sides: [&'s Side; 2],
    forward: HashMap<Option<Text>, Option<Text>>,
    backward: HashMap<Option<Text>, Option<Text>>,
    holes: Vec<[String; 2]>,
    pub shared: usize,
}

fn same_head(left: &Node, right: &Node) -> bool {
    left.kind == right.kind
        && same_meaning(left, right)
        && left.literal == right.literal
        && left.children.len() == right.children.len()
}

pub(crate) fn holds_jump(node: &Tree) -> bool {
    contains(node, &|node| node.is_jump(), &|node| node.is("lambda"))
}

fn slot_label<'n>(node: &Node, child: &'n Node, at: usize) -> &'n str {
    if Context::of_child(node, at).is_type {
        return "type";
    }
    let is_value = child.category() == "expression" && !node.is("evaluate");
    if is_value { "expression" } else { &child.kind }
}

pub(crate) fn coarse_key(node: &Node) -> String {
    let mut key = format!(
        "{}={}/{}",
        node.kind,
        node.value.as_deref().unwrap_or(""),
        node.children.len()
    );
    for (at, child) in node.children.iter().enumerate() {
        key.push(' ');
        key.push_str(slot_label(node, child, at));
    }
    key
}

/// The places that the longest common subsequence pairs up, or the equal ones at the same place in long lists.
pub(crate) fn common_places(left: &[String], right: &[String]) -> Vec<(usize, usize)> {
    if left.len() * right.len() > MAX_LIST_CELLS {
        let equal = |at: &usize| left[*at] == right[*at];
        return (0..left.len().min(right.len()))
            .filter(equal)
            .map(|at| (at, at))
            .collect();
    }
    let width = right.len() + 1;
    let mut table = vec![0_u32; (left.len() + 1) * width];
    for i in (0..left.len()).rev() {
        for j in (0..right.len()).rev() {
            table[i * width + j] = if left[i] == right[j] {
                table[(i + 1) * width + j + 1] + 1
            } else {
                table[(i + 1) * width + j].max(table[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j, mut places) = (0, 0, Vec::new());
    while i < left.len() && j < right.len() {
        if left[i] == right[j] {
            places.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if table[(i + 1) * width + j] >= table[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    places
}

impl<'s> Alignment<'s> {
    pub fn new(sides: [&'s Side; 2]) -> Self {
        Self {
            sides,
            forward: HashMap::new(),
            backward: HashMap::new(),
            holes: Vec::new(),
            shared: 0,
        }
    }

    pub fn has_holes(&self) -> bool {
        !self.holes.is_empty()
    }

    pub fn trees(&mut self, places: [usize; 2]) -> Aligned {
        self.align(places, Context::default())
    }

    /// Two runs of statements as if each was a block of its own.
    pub fn runs(&mut self, runs: [&[usize]; 2]) -> Aligned {
        self.statements(runs, Context::default())
    }

    fn nodes(&self, [left, right]: [usize; 2]) -> [&'s Tree; 2] {
        [self.sides[0].node(left), self.sides[1].node(right)]
    }

    /// Statements that have no partner on the other side leave a gap, so only lists that pair up one by one align.
    fn statements(&mut self, [left, right]: [&[usize]; 2], context: Context) -> Aligned {
        if left.len() != right.len() {
            return Err(Apart);
        }
        let pairs: Vec<[usize; 2]> = left.iter().zip(right).map(|(left, right)| [*left, *right]).collect();
        let exact = |side: usize| -> Vec<String> {
            let keys = pairs
                .iter()
                .map(|pair| key_of(self.sides[side].node(pair[side]), &EXACT));
            keys.collect()
        };
        let (own, theirs) = (exact(0), exact(1));
        if own != theirs {
            let mut is_anchor = vec![false; pairs.len()];
            for (at, other) in common_places(&own, &theirs) {
                if at != other {
                    return Err(Apart);
                }
                is_anchor[at] = true;
            }
            let fits = |(pair, is_anchor): (&[usize; 2], bool)| {
                let [left, right] = self.nodes(*pair);
                is_anchor || coarse_key(left) == coarse_key(right)
            };
            if !pairs.iter().zip(is_anchor).all(fits) {
                return Err(Apart);
            }
        }
        pairs.into_iter().try_for_each(|pair| self.align(pair, context))
    }

    fn descend(&mut self, [left, right]: [usize; 2], is_pattern: bool) -> Aligned {
        self.shared += 1;
        let pairs = self.sides[0]
            .children(left)
            .into_iter()
            .zip(self.sides[1].children(right));
        for (at, (one, other)) in pairs.enumerate() {
            let mut context = Context::of_child(self.sides[0].node(left), at);
            context.write |= is_pattern;
            self.align([one, other], context)?;
        }
        Ok(())
    }

    /// Whether two names stand for each other, now and wherever they appeared before.
    fn names(&mut self, left: &Node, right: &Node) -> bool {
        if !left.is_bound() || !right.is_bound() {
            let is_shared = !left.is_bound() && !right.is_bound() && same_meaning(left, right);
            self.shared += usize::from(is_shared);
            return is_shared;
        }
        let forward = self.forward.get(&left.value).cloned().flatten();
        let backward = self.backward.get(&right.value).cloned().flatten();
        if forward.is_some() || backward.is_some() {
            let is_same = forward == right.value && backward == left.value;
            self.shared += usize::from(is_same);
            return is_same;
        }
        self.forward.insert(left.value.clone(), right.value.clone());
        self.backward.insert(right.value.clone(), left.value.clone());
        self.shared += 1;
        true
    }

    fn hole(&mut self, left: &Tree, right: &Tree) -> Aligned {
        let keys = [key_of(left, &OWN), key_of(right, &OWN)];
        if self.holes.contains(&keys) {
            return Ok(());
        }
        self.holes.push(keys);
        if self.holes.len() > MAX_PARAMETERS || holds_jump(left) || holds_jump(right) {
            return Err(Apart);
        }
        Ok(())
    }

    fn value_hole(&mut self, left: &Tree, right: &Tree, context: Context) -> Aligned {
        let is_method = |node: &Node| node.is("member") || node.is("index");
        if is_unlike(left, right) || (context.callee && (is_method(left) || is_method(right))) {
            return Err(Apart);
        }
        self.hole(left, right)
    }

    fn types(&mut self, left: &Tree, right: &Tree) -> Aligned {
        if left.is("none") || right.is("none") {
            return Ok(());
        }
        if !left.is("type") || !right.is("type") {
            return Err(Apart);
        }
        if same_meaning(left, right) {
            self.shared += 1;
            return Ok(());
        }
        if is_unlike(left, right) {
            Err(Apart)
        } else {
            self.hole(left, right)
        }
    }

    fn structure(&mut self, places: [usize; 2], context: Context) -> Aligned {
        let [left, right] = self.nodes(places);
        if left.is("block") && right.is("block") {
            self.shared += 1;
            let lists = [self.sides[0].children(places[0]), self.sides[1].children(places[1])];
            return self.statements([&lists[0], &lists[1]], context);
        }
        if left.is("parameters") && right.is("parameters") && left.children.len() != right.children.len() {
            return Ok(());
        }
        if same_head(left, right) {
            self.descend(places, false)
        } else {
            Err(Apart)
        }
    }

    fn align(&mut self, places: [usize; 2], context: Context) -> Aligned {
        let [left, right] = self.nodes(places);
        if left.is("none") && right.is("none") {
            return Ok(());
        }
        let are_names = left.is("name") && right.is("name");
        if context.write {
            return match are_names {
                true => self.names(left, right).then_some(()).ok_or(Apart),
                false if same_head(left, right) => self.descend(places, left.is("expression")),
                false => Err(Apart),
            };
        }
        let categories = [left.category(), right.category()];
        if context.is_type || categories.contains(&"type") {
            return self.types(left, right);
        }
        if categories != ["expression"; 2] {
            return self.structure(places, context);
        }
        let is_shared = if are_names { self.names(left, right) } else { false };
        if is_shared {
            return Ok(());
        }
        if are_names || left.is("name") || !same_head(left, right) {
            return self.value_hole(left, right, context);
        }
        self.descend(places, false)
    }
}
