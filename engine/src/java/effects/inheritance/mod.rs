//! `OverrideDropsBaseState`: an override that moves the work of the overridden method elsewhere, so that a private
//! field of the base class misses its update while a method the subclass still inherits answers from that field.
//! "Elsewhere" is a call of the same method on another object, or a field of the subclass with the same name; an
//! override that only skips the update is often deliberate and is not reported.
pub(super) mod state;

use super::flow::method::MethodFlow;
use super::flow::program::{Program, is_abstract};
use super::report::Report;
use crate::java::bytecode::class::{ACC_ABSTRACT, ACC_STATIC, ClassFile, Method};
use crate::java::bytecode::code::opcodes::{INVOKESPECIAL, INVOKESTATIC, IRETURN, RETURN};
use crate::java::bytecode::code::{Node, Operand};
use crate::java::effects::classes::index::{ACC_BRIDGE, ACC_PRIVATE, ACC_PUBLIC, ACC_SYNTHETIC};
use crate::java::effects::classes::store::Loaded;
use crate::java::types::compiled::ACC_PROTECTED;
use state::{DEPTH, Fields, Key, Walk};
use std::collections::HashSet;
use std::sync::Arc;

pub const RULE: &str = "OverrideDropsBaseState";

const PLATFORM: &[&str] = &["java/", "javax/", "kotlin/"];

/// Methods that look at state to describe or copy the object, not to act on it.
const DESCRIBES: &[&str] = &[
    "toString",
    "equals",
    "hashCode",
    "readResolve",
    "writeReplace",
    "writeObject",
    "readObject",
    "finalize",
    "clone",
];

struct Override {
    method: usize,
    base: Arc<Loaded>,
    overridden: usize,
}

pub fn run(program: &Program, report: &mut Report) {
    let deferred = deferred(program);
    for class in program.index.project_classes() {
        let name = &class.class.name;
        if program.index.is_external(name) || program.index.imported(name).is_some() {
            continue;
        }
        for found in overrides(program, class) {
            let method = &found.base.class.methods[found.overridden];
            let called = (name.clone(), method.name.clone(), method.desc.clone());
            if !deferred.contains(&called) {
                check(program, report, class, &found);
            }
        }
    }
}

/// The classes that call a method of a superclass through `super` from any of their methods: an override there may
/// only be putting that call off.
fn deferred(program: &Program) -> HashSet<(Arc<str>, Arc<str>, Arc<str>)> {
    let mut found = HashSet::new();
    for class in program.index.project_classes() {
        let code = class.class.methods.iter().filter_map(|method| method.code.as_ref());
        for insn in code.flat_map(|code| code.nodes.iter().filter_map(Node::insn)) {
            if let Operand::Method(call) = &insn.operand
                && insn.opcode == INVOKESPECIAL
                && call.owner != class.class.name
            {
                found.insert((class.class.name.clone(), call.name.clone(), call.desc.clone()));
            }
        }
    }
    found
}

fn instance(method: &Method) -> bool {
    method.access & ACC_STATIC == 0 && !method.name.starts_with('<')
}

fn package(name: &str) -> &str {
    name.rfind('/').map_or("", |slash| &name[..slash])
}

/// The superclasses of a class that the build compiled, nearest first.
fn superclasses(program: &Program, class: &ClassFile) -> Vec<Arc<Loaded>> {
    let mut found: Vec<Arc<Loaded>> = Vec::new();
    let mut next = class.super_name.clone();
    while let Some(name) = next.filter(|_| found.len() < DEPTH) {
        let Some(node) = program.index.node(&name) else { break };
        next = node.class.super_name.clone();
        found.push(node.clone());
    }
    found
}

/// The project classes that extend a class, at any depth.
fn extenders<'p>(program: &'p Program, name: &str) -> Vec<&'p Arc<Loaded>> {
    let extends = |class: &&Arc<Loaded>| {
        superclasses(program, &class.class)
            .iter()
            .any(|parent| &*parent.class.name == name)
    };
    program.index.project_classes().iter().filter(extends).collect()
}

/// The method a bridge forwards to, which is the one a person wrote.
fn bridged(class: &ClassFile, bridge: usize) -> Option<usize> {
    let method = &class.methods[bridge];
    let code = method.code.as_ref()?;
    let call = code
        .nodes
        .iter()
        .filter_map(|node| node.insn())
        .find_map(|insn| match &insn.operand {
            Operand::Method(call) if call.name == method.name => Some(call.clone()),
            _ => None,
        })?;
    let found = class
        .methods
        .iter()
        .position(|target| target.name == call.name && target.desc == call.desc);
    found.filter(|target| *target != bridge)
}

fn overrides(program: &Program, class: &Arc<Loaded>) -> Vec<Override> {
    let parents = superclasses(program, &class.class);
    let mut found: Vec<Override> = Vec::new();
    for (at, method) in class.class.methods.iter().enumerate() {
        if !instance(method) || method.access & ACC_PRIVATE != 0 {
            continue;
        }
        let written = match method.access & (ACC_BRIDGE | ACC_SYNTHETIC) {
            0 => Some(at),
            _ if method.access & ACC_BRIDGE != 0 => bridged(&class.class, at),
            _ => None,
        };
        let Some(written) = written.filter(|written| !is_abstract(&class.class.methods[*written])) else {
            continue;
        };
        let Some((base, overridden)) = inherited(&parents, &class.class.name, method) else {
            continue;
        };
        if !found.iter().any(|known| known.method == written) {
            found.push(Override {
                method: written,
                base,
                overridden,
            });
        }
    }
    found
}

/// The concrete method of a superclass that a method of `subclass` replaces.
fn inherited(parents: &[Arc<Loaded>], subclass: &str, method: &Method) -> Option<(Arc<Loaded>, usize)> {
    for parent in parents {
        let at = parent
            .class
            .methods
            .iter()
            .position(|one| one.name == method.name && one.desc == method.desc);
        let Some(at) = at else { continue };
        let found = &parent.class.methods[at];
        let hidden = found.access & ACC_PRIVATE != 0;
        let package_only = found.access & (ACC_PUBLIC | u32::from(ACC_PROTECTED)) == 0
            && package(&parent.class.name) != package(subclass);
        if hidden || package_only || !instance(found) {
            continue;
        }
        let written = match found.access & ACC_BRIDGE {
            0 => Some(at),
            _ => bridged(&parent.class, at),
        };
        if written.is_none() {
            continue;
        }
        return written
            .filter(|at| !is_abstract(&parent.class.methods[*at]))
            .map(|at| (parent.clone(), at));
    }
    None
}

/// An override that only throws, does nothing or answers with a constant turns the behaviour off on purpose.
fn disabled(flow: &MethodFlow) -> bool {
    let returns = (0..flow.len()).any(|at| (i32::from(IRETURN)..=i32::from(RETURN)).contains(&flow.opcode(at)));
    let touches = (0..flow.len()).any(|at| {
        flow.field(at).is_some()
            || flow.dynamic(at).is_some()
            || flow.call(at).is_some_and(|call| &*call.name != "<init>")
    });
    !returns || !touches
}

fn check(program: &Program, report: &mut Report, class: &Arc<Loaded>, found: &Override) {
    let flow = program.flow(class, found.method);
    if !flow.analyzed() || disabled(&flow) {
        return;
    }
    let base = &found.base;
    let overridden = program.flow(base, found.overridden);
    let written = Walk::private(program, base).from(overridden).written;
    if written.is_empty() {
        return;
    }
    let reached = Walk::whole(program, class).owned_by(base).from(flow.clone());
    let key = (base.class.name.clone(), Key::of(&base.class.methods[found.overridden]));
    if reached.escapes || reached.methods.contains(&key) {
        return;
    }
    let mut dropped: Fields = written.difference(&reached.written).cloned().collect();
    if !forwards(program, &flow, &base.class, &base.class.methods[found.overridden]) {
        let own = Walk::whole(program, class).from(flow.clone()).written;
        dropped.retain(|field| own.contains(field) && shadows(&class.class, &base.class, field));
    }
    if dropped.is_empty() {
        return;
    }
    for (field, reader) in readers(program, class, base, found.overridden, &dropped) {
        let at = (0..flow.len()).find(|at| flow.line(*at) > 0).unwrap_or(0);
        let extra = vec![("field", field.clone().into()), ("reader", reader.into())];
        report.add(RULE, &flow, at, format!("{}|{field}", flow.name), extra);
    }
}

/// Whether the subclass declares a field with the name and type of the base's; a generic field of the base is an
/// `Object` once compiled.
fn shadows(class: &ClassFile, base: &ClassFile, name: &str) -> bool {
    let kind = |class: &ClassFile| {
        class
            .fields
            .iter()
            .find(|field| &*field.name == name)
            .map(|field| field.desc.clone())
    };
    kind(class)
        .zip(kind(base))
        .is_some_and(|(own, inherited)| own == inherited || &*inherited == "Ljava/lang/Object;")
}

/// Whether the method hands its work to a method of its own name and parameters on an object other than `this`.
/// A JDK or Kotlin receiver that is no supertype of the base (a `Supplier`, an `Iterator`) only shares the name.
fn forwards(program: &Program, flow: &MethodFlow, base: &ClassFile, overridden: &Method) -> bool {
    let def = flow.def();
    let parameters = |desc: &str| desc.split(')').next().unwrap_or_default().to_string();
    (0..flow.len()).any(|at| {
        let called = flow
            .call(at)
            .filter(|call| call.name == def.name && flow.opcode(at) != i32::from(INVOKESTATIC));
        let Some(call) = called else { return false };
        let same = parameters(&call.desc) == parameters(&def.desc);
        let erased = call.owner == base.name && parameters(&call.desc) == parameters(&overridden.desc);
        let unrelated =
            PLATFORM.iter().any(|prefix| call.owner.starts_with(prefix)) && !is_kind(program, base, &call.owner);
        let other = flow
            .receiver(at)
            .is_some_and(|receiver| !state::is_this(flow, receiver));
        (same || erased) && !unrelated && other
    })
}

/// Whether `wanted` is the class itself, one of its superclasses or one of the interfaces they declare.
fn is_kind(program: &Program, class: &ClassFile, wanted: &str) -> bool {
    let has = |class: &ClassFile| &*class.name == wanted || class.interfaces.iter().any(|one| &**one == wanted);
    let parents = superclasses(program, class);
    has(class) || parents.iter().any(|parent| has(&parent.class))
}

/// For each dropped field, the first method of the base that the subclass inherits and that reads it.
fn readers(
    program: &Program,
    class: &Arc<Loaded>,
    base: &Arc<Loaded>,
    overridden: usize,
    dropped: &Fields,
) -> Vec<(String, String)> {
    let mut replaced: Vec<&Method> = class.class.methods.iter().collect();
    let between: Vec<Arc<Loaded>> = superclasses(program, &class.class)
        .into_iter()
        .take_while(|node| node.class.name != base.class.name)
        .collect();
    replaced.extend(between.iter().flat_map(|node| node.class.methods.iter()));
    if class.class.access & ACC_ABSTRACT != 0 {
        replaced.extend(
            extenders(program, &class.class.name)
                .into_iter()
                .flat_map(|node| node.class.methods.iter()),
        );
    }
    replaced.retain(|method| method.access & (ACC_SYNTHETIC | ACC_BRIDGE) == 0);
    let mut found: Vec<(String, String)> = Vec::new();
    for (at, method) in base.class.methods.iter().enumerate() {
        let generated = method.access & (ACC_SYNTHETIC | ACC_BRIDGE) != 0;
        let hidden = method.access & ACC_PUBLIC == 0;
        let gone = replaced
            .iter()
            .any(|one| one.name == method.name && one.desc == method.desc);
        let skipped = at == overridden || generated || hidden || gone || DESCRIBES.contains(&&*method.name);
        if skipped || !instance(method) || is_abstract(method) {
            continue;
        }
        let seen = Walk::private(program, base).from(program.flow(base, at));
        for field in dropped.intersection(&seen.read) {
            if !seen.written_directly.contains(field)
                && !seen.null_checked.contains(field)
                && !found.iter().any(|(known, _)| known == &**field)
            {
                found.push((field.to_string(), method.name.to_string()));
            }
        }
    }
    found.sort();
    found
}
