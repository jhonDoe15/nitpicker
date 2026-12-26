use super::{Frame, Size, Sizes};
use crate::java::bytecode::class::ACC_ENUM;
use crate::java::bytecode::code::opcodes::{ANEWARRAY, ICONST_0, INVOKESTATIC, NEWARRAY};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::MethodFlow;
use std::ops::Range;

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
        let owner = &*call.owner;
        if let Some(found) = self.factory(frame, at, depth) {
            return Some(found);
        }
        if flow.is(at, INVOKESTATIC) {
            let values = &*call.name == "values" && *call.desc == format!("()[L{owner};");
            let node = self.program.index.node(owner);
            let constants = node.is_some_and(|node| node.class.access & ACC_ENUM != 0);
            return (values && constants).then_some(Size::Fixed);
        }
        if !owner.starts_with('[') && !self.program.index.is_subtype_of_any(owner, CONTAINERS) {
            return None;
        }
        let keeps = match &*call.name {
            "limit" => return Some(Self::bounded(flow, at, 0..1)),
            "subList" => return Some(Self::bounded(flow, at, 0..2)),
            "collect" => self.collects_each(frame, at),
            "toArray" => Self::sized_by_source(frame, at),
            name if KEEPING.contains(&name) => true,
            _ => return None,
        };
        Some(if keeps {
            self.value(frame, flow.receiver(at), depth + 1)
        } else {
            Size::Unknown
        })
    }

    /// The size of what a static method of the JDK makes from its arguments.
    fn factory(&self, frame: &Frame<'_>, at: usize, depth: usize) -> Option<Size> {
        let flow = &frame.flow;
        let call = flow.call(at)?;
        let kinds = descriptor::arguments(&call.desc);
        let is_listed = matches!(kinds.as_slice(), [only] if only.starts_with('['));
        let first = || Some(self.value(frame, flow.argument(at, 0), depth + 1));
        let spread = || if is_listed { first() } else { Some(Size::Fixed) };
        match (&*call.owner, &*call.name) {
            ("java/util/Set", "copyOf") => Some(Size::Unknown),
            ("java/util/Set", _) if is_listed => Some(Size::Unknown),
            (owner, "of" | "ofEntries") if FACTORIES.contains(&owner) => spread(),
            (owner, "copyOf") if FACTORIES.contains(&owner) => first(),
            ("java/util/Arrays", "asList") => first(),
            ("java/util/Arrays", "stream") if kinds.len() > 1 => Some(Self::bounded(flow, at, 1..3)),
            ("java/util/Arrays", "stream") => first(),
            ("java/util/stream/Stream", "of") => spread(),
            ("java/util/EnumSet", "allOf" | "of") => Some(Size::Fixed),
            ("java/util/Collections", name) if name.starts_with("unmodifiable") => first(),
            ("java/util/Collections", name) if name.starts_with("empty") || name.starts_with("singleton") => {
                Some(Size::Fixed)
            }
            _ => None,
        }
    }

    /// The size of a part whose bounds are those arguments.
    fn bounded(flow: &MethodFlow, at: usize, mut arguments: Range<usize>) -> Size {
        let constant = arguments.all(|argument| Self::constant(flow, flow.argument(at, argument)));
        if constant { Size::Fixed } else { Size::Unknown }
    }

    fn sized_by_source(frame: &Frame<'_>, at: usize) -> bool {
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
        let Some(collector) = Self::single_call(flow, flow.argument(at, 0)) else {
            return false;
        };
        let Some(made) = flow.call(collector) else { return false };
        &*made.owner == "java/util/stream/Collectors"
            && (matches!(&*made.name, "toList" | "toUnmodifiableList")
                || (&*made.name == "toMap" && descriptor::argument_count(&made.desc) == 2))
    }
}
