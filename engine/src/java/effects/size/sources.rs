use super::{Frame, Size, Sizes};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::kinds::summaries;
use regex::Regex;
use std::sync::{Arc, LazyLock};

const QUERY: &str = "Lorg/springframework/data/jpa/repository/Query;";
const QUERIES: &[&str] = &["jakarta/persistence/Query", "javax/persistence/Query"];
const MANAGERS: &[&str] = &["jakarta/persistence/EntityManager", "javax/persistence/EntityManager"];
const JDBC: &[&str] = &[
    "org/springframework/jdbc/core/JdbcOperations",
    "org/springframework/jdbc/core/namedparam/NamedParameterJdbcOperations",
];
const REST: &str = "org/springframework/web/client/RestOperations";
const MANY: &[&str] = &["java/lang/Iterable", "java/util/stream/BaseStream"];
const PREFIXES: &[&str] = &["find", "read", "get", "query", "search", "stream"];
const STEPS: &[&str] = &[
    "setParameter",
    "setMaxResults",
    "setFirstResult",
    "setFlushMode",
    "setLockMode",
    "setTimeout",
    "setCacheable",
    "setReadOnly",
    "setHint",
];
static FIRST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(find|read|get|query|search|stream)(Distinct)?(First|Top)\d*(\p{Lu}.*)?$").expect("pattern")
});
pub(super) static NARROWED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(limit|top|rownum|distinct|fetch\s+(first|next)|group\s+by|",
        r"(count|sum|min|max|avg|row_number|rank|dense_rank)\s*\()",
    ))
    .expect("pattern")
});

impl Sizes<'_> {
    pub(super) fn source(&self, frame: &Frame<'_>, at: usize, depth: usize) -> Option<Size> {
        let flow = &frame.flow;
        let call = flow.call(at)?;
        let (owner, name) = (&*call.owner, &*call.name);
        let index = &self.program.index;
        if let Some(found) = self.mapper(flow, at) {
            return Some(found);
        }
        if self.program.kinds.is_repository(owner) {
            return self.repository_source(frame, at, depth);
        }
        let label = || summaries::label(&call.owner, &call.name, &call.desc);
        let data = |is_data: bool, open: bool| {
            Some(if is_data {
                Size::data(label(), open)
            } else {
                Size::Unknown
            })
        };
        match name {
            "getResultList" | "getResultStream" if index.is_subtype_of_any(owner, QUERIES) => {
                return Some(self.query(flow, at, &label()));
            }
            "query" | "queryForList" | "queryForStream" if index.is_subtype_of_any(owner, JDBC) => {
                let text = self.text(flow, flow.argument(at, 0));
                let open = text.is_some_and(|sql| !NARROWED.is_match(&sql));
                return data(open && many(self, call), true);
            }
            "readAllLines" | "lines" | "list" | "walk" if owner == "java/nio/file/Files" => return data(true, false),
            "lines" if index.is_subtype(owner, "java/io/BufferedReader") => return data(true, false),
            "getForObject" if index.is_subtype(owner, REST) => {
                return data(self.array_class(flow, flow.argument(at, 1)), false);
            }
            _ => {}
        }
        let getter = descriptor::argument_count(&call.desc) == 0 && many(self, call);
        let sent = getter && Self::sent_in_request(flow, flow.receiver(at)) && self.plain_getter(call);
        sent.then(|| Size::data("request body", false))
    }

    /// What a call of a repository gives; nothing for a method whose body can be read.
    fn repository_source(&self, frame: &Frame<'_>, at: usize, depth: usize) -> Option<Size> {
        let flow = &frame.flow;
        let call = flow.call(at)?;
        let (owner, name) = (&*call.owner, &*call.name);
        if matches!(name, "findAllById" | "saveAll" | "saveAllAndFlush") {
            return Some(self.value(frame, flow.argument(at, 0), depth + 1));
        }
        if let Some((node, method)) = self.program.declaration(owner, name, &call.desc) {
            if node.method(method).code.is_some() {
                return None;
            }
            if self.implemented(&node.class.name, name, &call.desc) {
                return Some(Size::Unknown);
            }
        }
        Some(self.repository(call))
    }

    fn implemented(&self, kind: &str, name: &str, desc: &str) -> bool {
        let index = &self.program.index;
        index
            .implementations(kind)
            .iter()
            .any(|node| index.declared(&node.class.name, name, desc).is_some())
    }

    fn repository(&self, call: &Member) -> Size {
        let subject = call.name.split("By").next().unwrap_or_default();
        if FIRST.is_match(subject) {
            return Size::Fixed;
        }
        let arguments = descriptor::arguments(&call.desc);
        let paged = arguments
            .iter()
            .any(|kind| kind.ends_with("/Pageable;") || kind.ends_with("/Limit;"));
        let declared = self.program.declaration(&call.owner, &call.name, &call.desc);
        let text = declared.map_or_else(Vec::new, |(owner, method)| {
            annotations::strings(owner.method(method).annotation(QUERY), "value")
        });
        let finder = PREFIXES.iter().any(|prefix| call.name.starts_with(prefix)) || !text.is_empty();
        let keyed = arguments
            .iter()
            .any(|kind| !kind.ends_with("/Sort;") && many_type(self, kind));
        let narrowed = subject.contains("Distinct") || text.iter().any(|query| NARROWED.is_match(query));
        if paged || keyed || narrowed || !finder || !many(self, call) {
            return Size::Unknown;
        }
        let whole = &*call.name == "findAll" && arguments.iter().all(|kind| kind.ends_with("/Sort;"));
        Size::data(summaries::label(&call.owner, &call.name, &call.desc), !whole)
    }

    fn query(&self, flow: &MethodFlow, results: usize, label: &str) -> Size {
        let Some(root) = self.query_root(flow, flow.receiver(results)) else {
            return Size::Unknown;
        };
        let manager = |call: &&Arc<Member>| {
            matches!(&*call.name, "createQuery" | "createNativeQuery")
                && self.program.index.is_subtype_of_any(&call.owner, MANAGERS)
        };
        if flow.call(root).as_ref().is_none_or(|called| !manager(called)) {
            return Size::Unknown;
        }
        for at in 0..flow.len() {
            let Some(call) = flow.call(at) else { continue };
            let limits = &*call.name == "setMaxResults"
                && at < results
                && self.query_root(flow, flow.receiver(at)) == Some(root);
            if limits {
                let always = (root..at).all(|from| flow.jump(from).is_none());
                let fixed = always && Self::constant(flow, flow.argument(at, 0));
                return if fixed { Size::Fixed } else { Size::Unknown };
            }
            let arguments = 0..descriptor::argument_count(&call.desc);
            let handed = arguments
                .into_iter()
                .any(|position| self.query_root(flow, flow.argument(at, position)) == Some(root));
            if handed {
                return Size::Unknown;
            }
        }
        let Some(text) = self.text(flow, flow.argument(root, 0)) else {
            return Size::Unknown;
        };
        if NARROWED.is_match(&text) {
            return Size::Unknown;
        }
        Size::data(label, text.to_ascii_lowercase().contains(" where "))
    }

    fn query_root(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<usize> {
        let mut at = Self::single_call(flow, value)?;
        for _ in 0..12 {
            let call = flow.call(at)?;
            if !STEPS.contains(&&*call.name) {
                return Some(at);
            }
            at = Self::single_call(flow, flow.receiver(at))?;
        }
        None
    }

    pub(super) fn single_call(flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<usize> {
        let terminals = Origins::new(flow).identity(value).terminals;
        let [single] = terminals.items() else { return None };
        let at = *single as usize;
        flow.call(at).map(|_| at)
    }

    fn constant_of(flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<Const> {
        let terminals = Origins::new(flow).identity(value).terminals;
        let [single] = terminals.items() else { return None };
        match &flow.insn(*single as usize)?.operand {
            Operand::Ldc(constant) => Some(constant.clone()),
            _ => None,
        }
    }

    pub(super) fn text(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<String> {
        match Self::constant_of(flow, value)? {
            Const::Text(text) => Some(text.to_string()),
            _ => None,
        }
    }

    fn array_class(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> bool {
        matches!(Self::constant_of(flow, value), Some(Const::Class(name)) if name.starts_with('['))
    }
}

pub(super) fn many(sizes: &Sizes<'_>, call: &Member) -> bool {
    many_type(sizes, descriptor::returns(&call.desc))
}

pub(super) fn many_type(sizes: &Sizes<'_>, desc: &str) -> bool {
    desc.starts_with('[')
        || desc
            .strip_prefix('L')
            .and_then(|rest| rest.strip_suffix(';'))
            .is_some_and(|kind| {
                let index = &sizes.program.index;
                index.is_subtype_of_any(kind, MANY) || index.is_subtype(kind, "java/util/Map")
            })
}
