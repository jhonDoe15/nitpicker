//! Which library calls can run no project code that the walk has not followed: by what they are called on and what
//! they are given. Anything that can hold such code, a function, stream, iterator or view, is not on the lists.
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;

/// Types whose values hold no code of the project.
const VALUES: &[&str] = &[
    "java/lang/String",
    "java/lang/StringBuilder",
    "java/lang/StringBuffer",
    "java/lang/Integer",
    "java/lang/Long",
    "java/lang/Boolean",
    "java/lang/Double",
    "java/lang/Float",
    "java/lang/Short",
    "java/lang/Byte",
    "java/lang/Character",
    "java/lang/Number",
    "java/math/BigDecimal",
    "java/math/BigInteger",
    "java/util/Date",
    "java/util/UUID",
    "java/util/Locale",
    "java/util/Optional",
    "org/slf4j/Logger",
    "org/apache/logging/log4j/Logger",
];
const VALUE_PACKAGES: &[&str] = &["java/sql/", "java/time/"];
/// Classes whose static methods only work on what they are given.
const STATICS: &[&str] = &[
    "java/lang/Math",
    "java/lang/System",
    "java/util/Objects",
    "java/util/Arrays",
    "java/util/Collections",
    "java/util/List",
    "java/util/Set",
    "java/util/Map",
    "java/util/regex/Pattern",
    "com/google/common/base/Strings",
    "com/google/common/collect/Sets",
    "com/google/common/collect/Lists",
    "com/google/common/collect/Maps",
    "com/google/common/collect/ImmutableList",
    "com/google/common/collect/ImmutableSet",
    "com/google/common/collect/ImmutableMap",
    "org/slf4j/LoggerFactory",
    "org/apache/commons/lang3/StringUtils",
    "org/springframework/util/StringUtils",
];
const COLLECTIONS: &[&str] = &[
    "java/lang/Iterable",
    "java/util/Collection",
    "java/util/List",
    "java/util/Set",
    "java/util/Map",
    "java/util/ArrayList",
    "java/util/LinkedList",
    "java/util/HashSet",
    "java/util/LinkedHashSet",
    "java/util/TreeSet",
    "java/util/HashMap",
    "java/util/LinkedHashMap",
    "java/util/TreeMap",
];
const PLAIN: &[&str] = &[
    "java/lang/Object",
    "java/lang/CharSequence",
    "java/lang/Class",
    "org/slf4j/Marker",
];
const EMPTY: &[&str] = &["java/lang/", "java/util/"];

fn value(owner: &str) -> bool {
    VALUES.contains(&owner) || VALUE_PACKAGES.iter().any(|start| owner.starts_with(start))
}

/// What a parameter of a library method can be handed.
pub enum Taken {
    /// Nothing that runs.
    Plain,
    /// A collection, which must be one the method made.
    Collection,
    /// A function of some kind, which must be a lambda the walk follows.
    Code,
}

pub fn taken(descriptor: &str) -> Taken {
    let Some(name) = descriptor.trim_start_matches('[').strip_prefix('L') else {
        return Taken::Plain;
    };
    let name = name.trim_end_matches(';');
    let exception = name.starts_with("java/") && (name.ends_with("Exception") || name.ends_with("Throwable"));
    if value(name) || PLAIN.contains(&name) || exception {
        Taken::Plain
    } else if COLLECTIONS.contains(&name) {
        Taken::Collection
    } else {
        Taken::Code
    }
}

/// Whether the value is a collection that the method itself made, so that it is no view over project code.
pub fn made_here(flow: &MethodFlow, given: Option<Sources<'_>>) -> bool {
    let identity = Origins::new(flow).identity(given);
    let fresh = |node: &u32| {
        let node = *node as usize;
        if let Some(Operand::Type(kind)) = flow.insn(node).map(|insn| &insn.operand) {
            return kind.starts_with("java/util/");
        }
        flow.call(node).is_some_and(|call| factory(call))
    };
    identity.parameters.items().is_empty() && identity.terminals.items().iter().all(fresh)
}

fn factory(call: &Member) -> bool {
    let guava = ["Sets", "Lists", "Maps"]
        .iter()
        .any(|one| call.owner.ends_with(&format!("common/collect/{one}")));
    let of = matches!(&*call.owner, "java/util/List" | "java/util/Set" | "java/util/Map") && &*call.name == "of";
    let collections = &*call.owner == "java/util/Collections" && call.name.starts_with("empty");
    guava && call.name.starts_with("new") || of || collections
}

/// Whether what the method is called on holds no code of the project.
pub fn receiver(flow: &MethodFlow, at: usize, call: &Member, fixed: bool) -> bool {
    if fixed {
        return STATICS.contains(&&*call.owner) || value(&call.owner);
    }
    if &*call.name == "<init>" {
        return EMPTY.iter().any(|start| call.owner.starts_with(start));
    }
    match &*call.owner {
        "java/lang/Object" => &*call.name == "getClass",
        "java/lang/Class" => matches!(&*call.name, "getName" | "getSimpleName"),
        owner if owner.starts_with("java/") && owner.ends_with("Exception") => true,
        owner if COLLECTIONS.contains(&owner) => made_here(flow, flow.receiver(at)),
        owner => value(owner),
    }
}
