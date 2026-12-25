//! `rows/Projections.java`: `EntityLoadedForOneColumn`, entities loaded to read one column of each, and
//! `EntityLoadedForExistence`, an entity or a count loaded only to test whether a row exists.
use super::uses::Uses;
use super::{Rows, accessor, simple_name, word};
use crate::java::bytecode::code::opcodes::*;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::jdk;
use crate::java::effects::kinds::summaries;
use crate::java::effects::report::Report;

pub const COLUMN: &str = "EntityLoadedForOneColumn";
pub const EXISTENCE: &str = "EntityLoadedForExistence";
const NOT_COLUMNS: &[&str] = &[
    "ManyToOne",
    "OneToOne",
    "OneToMany",
    "ManyToMany",
    "ElementCollection",
    "Transient",
    "Embedded",
];
const ACC_TRANSIENT: u32 = 0x0080;

struct Projections<'a> {
    program: &'a Program,
    rows: Rows<'a>,
    report: &'a mut Report,
}

/// `count([A-Z]\w*)?`.
fn count_name(name: &str) -> bool {
    name.strip_prefix("count").is_some_and(|rest| {
        rest.is_empty() || (rest.starts_with(|first: char| first.is_ascii_uppercase()) && word(rest))
    })
}

pub fn run(program: &Program, report: &mut Report) {
    let mut rule = Projections {
        program,
        rows: Rows::new(program),
        report,
    };
    for flow in program.entries().iter() {
        if !flow.analyzed() {
            continue;
        }
        let mut uses = None;
        for index in 0..flow.len() {
            let Some(call) = flow.call(index) else { continue };
            let count = program.kinds.is_repository(&call.owner)
                && count_name(&call.name)
                && descriptor::returns(&call.desc) == "J";
            let loaded = rule.rows.finder(call) && (rule.rows.single(call) || rule.rows.collection(call));
            if !count && !loaded {
                continue;
            }
            let uses = uses.get_or_insert_with(|| Uses::new(flow));
            if count {
                rule.counted(flow, uses, index, call);
            } else if rule.rows.single(call) {
                rule.present(flow, uses, index, call);
            } else {
                rule.column(flow, uses, index, call);
            }
        }
    }
}

fn separates(jump: i32, count_first: bool, zero: bool) -> bool {
    let codes: &[u8] = match (count_first, zero) {
        (true, true) => &[IFEQ, IFNE, IFLE, IFGT],
        (true, false) => &[IFLT, IFGE],
        (false, true) => &[IFEQ, IFNE, IFLT, IFGE],
        (false, false) => &[IFGT, IFLE],
    };
    codes.iter().any(|code| i32::from(*code) == jump)
}

impl Projections<'_> {
    fn counted(&mut self, flow: &MethodFlow, uses: &Uses, index: usize, call: &Member) {
        let users = uses.of(index);
        let [compare] = users[..] else { return };
        if !flow.is(compare, LCMP) {
            return;
        }
        let jumps = uses.of(compare);
        let operands = flow.operands(compare);
        let ([jump], [_, _]) = (&jumps[..], &operands[..]) else {
            return;
        };
        for (position, operand) in operands.iter().enumerate() {
            let constant = if let [only] = operand {
                flow.opcode(*only as usize)
            } else {
                -1
            };
            let (zero, one) = (constant == i32::from(LCONST_0), constant == i32::from(LCONST_1));
            if (zero || one) && separates(flow.opcode(*jump), position == 1, zero) {
                self.existence(flow, index, call, "count");
            }
        }
    }

    fn present(&mut self, flow: &MethodFlow, uses: &Uses, index: usize, call: &Member) {
        let users = uses.of(index);
        let [user] = users[..] else { return };
        if self.rows.entity_of(call).is_none() {
            return;
        }
        let optional = |test: &Member| {
            (&*test.name == "isPresent" || &*test.name == "isEmpty") && &*test.owner == "java/util/Optional"
        };
        let tested =
            flow.is(user, IFNULL) || flow.is(user, IFNONNULL) || flow.call(user).is_some_and(|test| optional(test));
        if tested {
            self.existence(flow, index, call, "loaded");
        }
    }

    fn existence(&mut self, flow: &MethodFlow, index: usize, call: &Member, form: &str) {
        let origin = summaries::label(&call.owner, &call.name, &call.desc);
        let detail = format!("{}|{origin}", flow.name());
        self.report.add(
            EXISTENCE,
            flow,
            index,
            detail,
            vec![("form", form.into()), ("origin", origin.into())],
        );
    }

    fn column(&mut self, flow: &MethodFlow, uses: &Uses, index: usize, call: &Member) {
        let Some(entity) = self.rows.entity_of(call) else {
            return;
        };
        let Some(getter) = self.getter(flow, uses, index) else {
            return;
        };
        if !self.is_column(&entity, &getter) {
            return;
        }
        let origin = summaries::label(&call.owner, &call.name, &call.desc);
        let detail = format!("{}|{origin}|{getter}", flow.name());
        let extra = vec![
            ("entity", simple_name(&entity.class.name).into()),
            ("property", getter.into()),
            ("origin", origin.into()),
        ];
        self.report.add(COLUMN, flow, index, detail, extra);
    }

    fn getter(&self, flow: &MethodFlow, uses: &Uses, index: usize) -> Option<String> {
        let users = uses.of(index);
        if let [user] = users[..] {
            if flow.call(user).is_some_and(|stream| &*stream.name == "stream") {
                let next = uses.of(user);
                return if let [map] = next[..] {
                    self.mapped(flow, map)
                } else {
                    None
                };
            }
        }
        let mut iterator = None;
        for user in users {
            let name = flow.call(user).map(|call| &*call.name);
            if name == Some("iterator") {
                iterator = Some(user);
            } else if name != Some("collectionSizeOrDefault") {
                return None;
            }
        }
        self.looped(flow, uses, iterator?)
    }

    fn mapped(&self, flow: &MethodFlow, map: usize) -> Option<String> {
        if !flow.call(map).is_some_and(|call| &*call.name == "map") {
            return None;
        }
        for lambda in self.program.lambdas(flow).iter() {
            if lambda.consumer != Some(map) {
                continue;
            }
            if let Some(target) = &lambda.reference {
                return target.desc.starts_with("()").then(|| target.name.to_string());
            }
            if let [body] = &lambda.bodies[..] {
                let count = descriptor::argument_count(&body.def().desc);
                let slot = body.parameter_slot(count.saturating_sub(1));
                let element = |at: usize| body.is(at, ALOAD) && body.var(at) == Some(slot);
                return self.only(body, 0, body.len().saturating_sub(1), &element, false);
            }
        }
        None
    }

    fn looped(&self, flow: &MethodFlow, uses: &Uses, iterator: usize) -> Option<String> {
        for next in uses.of(iterator) {
            if !flow.call(next).is_some_and(|call| &*call.name == "next") {
                continue;
            }
            if let Some(found) = self.program.loops(flow).iter().find(|found| found.contains(next)) {
                return self.only(flow, found.start, found.end, &|at| at == next, true);
            }
        }
        None
    }

    /// The single getter the nodes `from` to `to` call on the element, when they call nothing else (but
    /// iteration, Kotlin intrinsics and, with `adds`, adding the value read to a collection).
    fn only(
        &self,
        flow: &MethodFlow,
        from: usize,
        to: usize,
        element: &dyn Fn(usize) -> bool,
        adds: bool,
    ) -> Option<String> {
        let origins = Origins::new(flow);
        let mut getter: Option<String> = None;
        let mut read: Option<usize> = None;
        for index in from..=to {
            if index >= flow.len() {
                break;
            }
            let Some(call) = flow.call(index) else { continue };
            let arguments = descriptor::argument_count(&call.desc);
            let added = adds
                && &*call.name == "add"
                && arguments == 1
                && read.is_some_and(|column| origins.depends_on(flow.argument(index, 0), |at| at == column));
            let plain = call.owner.starts_with("kotlin/jvm/internal/")
                || &*call.name == "hasNext"
                || &*call.name == "next"
                || added;
            let receiver = flow.receiver(index);
            let reads = accessor(&call.name, &["get", "is"])
                && arguments == 0
                && receiver.is_some()
                && origins.depends_on(receiver, element);
            if reads && getter.is_none() {
                getter = Some(call.name.to_string());
                read = Some(index);
            } else if !plain {
                return None;
            }
        }
        getter
    }

    fn is_column(&self, entity: &Loaded, getter: &str) -> bool {
        let rest = getter
            .strip_prefix("get")
            .or_else(|| getter.strip_prefix("is"))
            .unwrap_or(getter);
        let mut letters = rest.chars();
        let Some(first) = letters.next() else { return false };
        let property: String = std::iter::once(jdk::lower(first)).chain(letters).collect();
        let name = &*entity.class.name;
        let ancestors = self.program.index.ancestors(name);
        for kind in std::iter::once(name).chain(ancestors.order.iter().map(|it| &**it)) {
            let Some(header) = self.program.index.library(kind) else {
                continue;
            };
            let Some(node) = header.class() else { continue };
            let stored = |field: &&crate::java::bytecode::class::Field| {
                (*field.name == *property || &*field.name == getter) && stored_column(field)
            };
            if node.fields.iter().any(|field| stored(&field)) {
                return true;
            }
        }
        false
    }
}

fn stored_column(field: &crate::java::bytecode::class::Field) -> bool {
    if field.access & (crate::java::bytecode::class::ACC_STATIC | ACC_TRANSIENT) != 0 {
        return false;
    }
    let annotated = |name: &&str| {
        ["Ljakarta/persistence/", "Ljavax/persistence/"]
            .iter()
            .any(|namespace| field.annotation(&format!("{namespace}{name};")).is_some())
    };
    !NOT_COLUMNS.iter().any(annotated)
}
