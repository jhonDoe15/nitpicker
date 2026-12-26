//! Backward over a body: at each point, the paths whose current value is dereferenced on every way out of the
//! body that does not go through an exception handler. A `throw` statement and a `return` are ways out.
use super::effects::Mode;
use super::effects::{Effect, Test, Unit};
use super::redundant::{first_doing, joins};
use crate::engine::source::{ancestor, named_children};
use crate::java::flow::cfg::Exit;
use std::collections::HashMap;
use tree_sitter::Node;

const CATCHING_NULL: &[&str] = &["NullPointerException", "RuntimeException", "Exception"];

/// For the dereferences of parameters, as measured: a dereference that a `catch` of `NullPointerException`,
/// `RuntimeException` or `Exception`, a `finally` or a `synchronized` block around it would see does not count,
/// nor one in a `finally` body.
fn caught(unit: &Unit, block: usize, at: Node) -> bool {
    let handled = handled(unit, block, true);
    let within =
        |kinds: &[&str]| ancestor(at, kinds).is_some_and(|around| around.start_byte() >= unit.body.start_byte());
    handled || within(&["synchronized_statement"]) || within(&["finally_clause"])
}

/// Whether a `catch` of `NullPointerException`, `RuntimeException` or `Exception`, or with `finally` a `finally`, sees what
/// the block throws.
fn handled(unit: &Unit, block: usize, finally: bool) -> bool {
    let context = unit.finder.context;
    let named = |kind: &Node| CATCHING_NULL.contains(&context.text(*kind).rsplit('.').next().unwrap_or_default());
    unit.cfg.blocks[block]
        .catches
        .iter()
        .flatten()
        .any(|handler| (finally && handler.types.is_empty()) || handler.types.iter().any(named))
}

/// The paths a tested local copies on the way back: each taken once from a plain read of the one before.
fn copied(assigned: &HashMap<usize, Vec<&Effect>>, path: usize) -> Vec<usize> {
    let mut found = Vec::new();
    let mut at = path;
    while let Some(
        [
            Effect::Assign {
                from: Some(from),
                sources,
                ..
            },
        ],
    ) = assigned.get(&at).map(Vec::as_slice)
    {
        match sources.as_slice() {
            [source]
                if from.kind() == "identifier"
                    && !found.contains(source)
                    && assigned.get(source).is_none_or(|all| all.len() <= 1) =>
            {
                found.push(*source);
                at = *source;
            }
            _ => break,
        }
    }
    found
}

pub type Bits = Vec<u64>;

pub fn has(bits: &Bits, path: usize) -> bool {
    bits.get(path / 64).is_some_and(|word| word & (1 << (path % 64)) != 0)
}

fn set(bits: &mut Bits, path: usize, on: bool) {
    if let Some(word) = bits.get_mut(path / 64) {
        if on {
            *word |= 1 << (path % 64);
        } else {
            *word &= !(1 << (path % 64));
        }
    }
}

fn both(a: &Bits, b: &Bits) -> Bits {
    a.iter().zip(b).map(|(a, b)| a & b).collect()
}

/// The set where each block starts and where it ends.
pub fn run(unit: &Unit) -> (Vec<Bits>, Vec<Bits>) {
    let words = unit.finder.all.len() / 64 + 1;
    let count = unit.cfg.blocks.len();
    let leaves = leaving(unit);
    let starts = leaves
        .iter()
        .map(|leaves| vec![if *leaves { u64::MAX } else { 0 }; words]);
    let mut assigned: HashMap<usize, Vec<&Effect>> = HashMap::new();
    for effect in unit.effects.iter().flatten().flatten().filter(|_| unit.equals_rules()) {
        if let Effect::Assign { to, .. } = effect {
            assigned.entry(*to).or_default().push(effect);
        }
    }
    let mut walk = Backward {
        unit,
        starts: starts.collect(),
        assigned,
        thrown: thrown_on_null(unit),
    };
    let mut ends: Vec<Bits> = vec![vec![0; words]; count];
    let mut changed = true;
    while changed {
        changed = false;
        for block in (0..count).rev() {
            if !leaves[block] || walk.thrown.contains(&block) {
                continue;
            }
            let mut now = walk.end(block);
            ends[block].clone_from(&now);
            for effect in unit.effects[block]
                .iter()
                .rev()
                .flat_map(|effects| effects.iter().rev())
            {
                walk.undo(block, effect, &mut now);
            }
            if now != walk.starts[block] {
                walk.starts[block] = now;
                changed = true;
            }
        }
    }
    (walk.starts, ends)
}

/// The blocks from which the body is left at some point. A block from which it never is says nothing: without this, a
/// loop without an end would count as dereferencing everything.
fn leaving(unit: &Unit) -> Vec<bool> {
    let blocks = &unit.cfg.blocks;
    let mut leaves = vec![false; blocks.len()];
    let mut grown = true;
    while grown {
        grown = false;
        for (block, code) in blocks.iter().enumerate() {
            let is_onward = match &code.exit {
                Exit::End => true,
                Exit::Jump(to) => leaves[*to],
                Exit::Branch(_, holds, fails) => leaves[*holds] || leaves[*fails],
                Exit::Any(all) => all.iter().any(|to| leaves[*to]),
            };
            if is_onward && !leaves[block] {
                leaves[block] = true;
                grown = true;
            }
        }
    }
    leaves
}

struct Backward<'u, 'c, 'a> {
    unit: &'u Unit<'c, 'a>,
    /// Per block, the paths dereferenced on every way from its start.
    starts: Vec<Bits>,
    assigned: HashMap<usize, Vec<&'u Effect<'a>>>,
    /// The blocks that throw when a value is null.
    thrown: Vec<usize>,
}

impl Backward<'_, '_, '_> {
    /// The paths dereferenced on every way from the end of the block.
    fn end(&self, block: usize) -> Bits {
        let (unit, starts) = (self.unit, &self.starts);
        let words = starts[block].len();
        let mut now = match &unit.cfg.blocks[block].exit {
            Exit::End => vec![0; words],
            Exit::Jump(to) => starts[*to].clone(),
            Exit::Branch(_, holds, fails) => both(&starts[*holds], &starts[*fails]),
            Exit::Any(all) => {
                let start = vec![if all.is_empty() { 0 } else { u64::MAX }; words];
                all.iter().fold(start, |kept, to| both(&kept, &starts[*to]))
            }
        };
        let Some(test) = &unit.tests[block] else { return now };
        let null_way = self.null_way(block, test);
        let is_dereferenced = null_way.is_some_and(|way| has(&starts[way], test.path));
        set(&mut now, test.path, is_dereferenced);
        if let Some(way) = null_way {
            for alias in copied(&self.assigned, test.path) {
                set(&mut now, alias, has(&starts[way], alias));
            }
        }
        now
    }

    /// The way out on which a dereference of the tested value counts.
    fn null_way(&self, block: usize, test: &Test) -> Option<usize> {
        let cfg = &self.unit.cfg;
        let Exit::Branch(node, holds, fails) = &cfg.blocks[block].exit else {
            return None;
        };
        let does_meet = || first_doing(cfg, *holds) == first_doing(cfg, *fails);
        if self.unit.equals_rules() && !(test.compared && does_meet()) {
            return Some(if test.null_holds == Some(true) { *holds } else { *fails });
        }
        match test.null_holds {
            // An `instanceof` keeps what may be null on its false way: dereferenced there, it counts (not
            // under `!`, as measured).
            None if !negated(*node) => Some(*fails),
            Some(true) if self.thrown.contains(&first_doing(cfg, *holds)) => Some(*holds),
            _ => None,
        }
    }

    /// Goes back over one effect.
    fn undo(&self, block: usize, effect: &Effect, now: &mut Bits) {
        let unit = self.unit;
        match effect {
            Effect::Deref {
                path: Some(path), at, ..
            } => {
                let is_counted = if unit.equals_rules() {
                    !caught(unit, block, *at)
                } else {
                    !(unit.catching && handled(unit, block, false))
                };
                if is_counted {
                    set(now, *path, true);
                }
            }
            Effect::Deref { .. } | Effect::MayBeNull(_) => {}
            Effect::Assign { to, sources, .. } => {
                let is_wanted = has(now, *to);
                set(now, *to, false);
                for dependent in &unit.dependents[*to] {
                    set(now, *dependent, false);
                }
                for source in sources.iter().filter(|_| is_wanted) {
                    set(now, *source, true);
                }
            }
            Effect::Invalidate(forget) => {
                let (forgotten, reached) = unit.forgotten(forget);
                for path in forgotten.iter().chain(&reached) {
                    set(now, *path, false);
                }
            }
            Effect::Checked(path, _) => set(now, *path, false),
            Effect::Asserted => now.fill(0),
        }
    }
}

fn negated(node: tree_sitter::Node) -> bool {
    let mut inner = node;
    while let Some(above) = crate::engine::source::parent(inner) {
        match above.kind() {
            "parenthesized_expression" => inner = above,
            "unary_expression" => return true,
            _ => return false,
        }
    }
    false
}

/// For the parameters a body dereferences, as measured: the way where a comparison `== null` holds, when it
/// only throws a new `NullPointerException` that nothing catches and no other way leads there, counts as
/// dereferencing everything.
fn thrown_on_null(unit: &Unit) -> Vec<usize> {
    if unit.mode != Mode::Dereferences {
        return Vec::new();
    }
    null_throws(unit, true).into_iter().map(|(_, target)| target).collect()
}

/// The blocks ending in a comparison `== null` whose null way only throws a new `NullPointerException` (see
/// `thrown_on_null`), with the first block of that way. `handled`: also not when a `catch` or `finally` sees the throw.
pub fn null_throws(unit: &Unit, handled: bool) -> Vec<(usize, usize)> {
    let cfg = &unit.cfg;
    let context = unit.finder.context;
    let mut found = Vec::new();
    for (block, test) in unit.tests.iter().enumerate() {
        let (Some(test), Exit::Branch(_, holds, _)) = (test, &cfg.blocks[block].exit) else {
            continue;
        };
        if !test.compared || test.null_holds != Some(true) {
            continue;
        }
        let target = first_doing(cfg, *holds);
        let Some(step) = cfg.blocks[target].steps.first() else {
            continue;
        };
        let statement = if step.kind() == "throw_statement" {
            Some(*step)
        } else {
            ancestor(*step, &["throw_statement"])
        };
        let created = statement
            .filter(|statement| statement.start_byte() >= unit.body.start_byte())
            .and_then(|statement| statement.named_child(0))
            .filter(|thrown| thrown.kind() == "object_creation_expression")
            .filter(|thrown| !named_children(*thrown).iter().any(|part| part.kind() == "class_body"))
            .and_then(|thrown| thrown.child_by_field_name("type"));
        let named = created.is_some_and(|kind| {
            matches!(
                context.text(kind),
                "NullPointerException" | "java.lang.NullPointerException"
            )
        });
        if named && !joins(cfg, target) && !(handled && caught(unit, target, *step)) {
            found.push((block, target));
        }
    }
    found
}
