use super::{Frame, Size, Sizes};
use crate::java::bytecode::class::ACC_ENUM;
use crate::java::bytecode::code::opcodes::{ANEWARRAY, ICONST_0, INVOKESTATIC, NEWARRAY};
use crate::java::bytecode::descriptor;

const CONTAINERS: &[&str] = &[
    "java/util/Collection",
    "java/util/Map",
    "java/util/stream/BaseStream",
    "java/lang/Iterable",
];
const KEEPING: &[&str] = &[
    "stream",
    "parallelStream",
    "parallel",
    "sequential",
    "unordered",
    "filter",
    "sorted",
    "peek",
    "skip",
    "map",
    "mapToObj",
    "mapToInt",
    "mapToLong",
    "mapToDouble",
    "boxed",
    "takeWhile",
    "dropWhile",
    "toList",
    "iterator",
    "keySet",
    "values",
    "entrySet",
    "reversed",
    "clone",
];
const FACTORIES: &[&str] = &["java/util/List", "java/util/Set", "java/util/Map"];

impl Sizes<'_> {
    pub(super) fn call(&self, frame: &Frame<'_>, at: usize, depth: usize) -> Size {
        if let Some(found) = self.source(frame, at, depth) {
            return found;
        }
        match self.jdk(frame, at, depth) {
            Some(found) => found,
            None => self.returned(frame, at, depth),
        }
    }

    fn jdk(&self, frame: &Frame<'_>, at: usize, depth: usize) -> Option<Size> {
        let flow = &frame.flow;
        let call = flow.call(at)?;
        let (owner, name) = (&*call.owner, &*call.name);
        let kinds = descriptor::arguments(&call.desc);
        let first = || self.value(frame, flow.argument(at, 0), depth + 1);
        let spread = || match kinds.as_slice() {
            [only] if only.starts_with('[') => first(),
            _ => Size::Fixed,
        };
        let listed = matches!(kinds.as_slice(), [only] if only.starts_with('['));
        if owner == "java/util/Set" && (name == "copyOf" || listed) {
            return Some(Size::Unknown);
        }
        if FACTORIES.contains(&owner) && matches!(name, "of" | "ofEntries") {
            return Some(spread());
        }
        if FACTORIES.contains(&owner) && name == "copyOf" {
            return Some(first());
        }
        match (owner, name) {
            ("java/util/Arrays", "asList") => return Some(first()),
            ("java/util/Arrays", "stream") => {
                let ranged = kinds.len() > 1;
                let cut = || self.constant(flow, flow.argument(at, 1)) && self.constant(flow, flow.argument(at, 2));
                return Some(match ranged {
                    false => first(),
                    true if cut() => Size::Fixed,
                    true => Size::Unknown,
                });
            }
            ("java/util/stream/Stream", "of") => return Some(spread()),
            ("java/util/EnumSet", "allOf" | "of") => return Some(Size::Fixed),
            ("java/util/Collections", _) if name.starts_with("unmodifiable") => return Some(first()),
            ("java/util/Collections", _) if name.starts_with("empty") || name.starts_with("singleton") => {
                return Some(Size::Fixed);
            }
            _ => {}
        }
        if flow.is(at, INVOKESTATIC) {
            let values = name == "values" && *call.desc == format!("()[L{owner};");
            let constants = self
                .program
                .index
                .node(owner)
                .is_some_and(|node| node.class.access & ACC_ENUM != 0);
            return (values && constants).then_some(Size::Fixed);
        }
        if !owner.starts_with('[') && !self.program.index.is_subtype_of_any(owner, CONTAINERS) {
            return None;
        }
        let receiver = || self.value(frame, flow.receiver(at), depth + 1);
        let bounded = |count: usize| {
            let constant = (0..count).all(|at_| self.constant(flow, flow.argument(at, at_)));
            if constant { Size::Fixed } else { Size::Unknown }
        };
        match name {
            "limit" => Some(bounded(1)),
            "subList" => Some(bounded(2)),
            "collect" => Some(if self.collects_each(frame, at) {
                receiver()
            } else {
                Size::Unknown
            }),
            "toArray" => Some(if self.sized_by_source(frame, at) {
                receiver()
            } else {
                Size::Unknown
            }),
            _ if KEEPING.contains(&name) => Some(receiver()),
            _ => None,
        }
    }

    fn sized_by_source(&self, frame: &Frame<'_>, at: usize) -> bool {
        let flow = &frame.flow;
        let Some(call) = flow.call(at) else { return false };
        let kinds = descriptor::arguments(&call.desc);
        let Some(kind) = kinds.first() else { return true };
        if !kind.starts_with('[') {
            return true;
        }
        let Some(made) = flow.argument(at, 0).and_then(|sources| sources.first()) else {
            return false;
        };
        let made = *made as usize;
        let empty = flow
            .top(made)
            .and_then(|length| length.first())
            .is_some_and(|length| flow.is(*length as usize, ICONST_0));
        (flow.is(made, NEWARRAY) || flow.is(made, ANEWARRAY)) && empty
    }

    fn collects_each(&self, frame: &Frame<'_>, at: usize) -> bool {
        let flow = &frame.flow;
        let Some(collector) = self.single_call(flow, flow.argument(at, 0)) else {
            return false;
        };
        let Some(made) = flow.call(collector) else { return false };
        &*made.owner == "java/util/stream/Collectors"
            && (matches!(&*made.name, "toList" | "toUnmodifiableList")
                || (&*made.name == "toMap" && descriptor::argument_count(&made.desc) == 2))
    }
}
