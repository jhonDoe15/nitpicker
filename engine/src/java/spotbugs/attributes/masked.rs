//! MF_CLASS_MASKS_FIELD: an instance field that is not private and has the name of a public or protected instance
//! field of a superclass written in another file. Reported only when the run uses both. Each of the two scores 1 when
//! code reads it, and 2 when code stores into it that is not part of construction, else 1 for a store. Part of it are
//! constructors, instance initializers, private methods, lambdas, methods named `init` or `initialize` and those a
//! constructor of the class calls on `this`. A sum of 5 or 6 is priority 1, 3 or 4 priority 2, less priority 3. One priority higher for a superclass field of a reference type outside `java.lang`; one lower
//! each when the two differ in access, `volatile`, `transient` or `final` and when the field itself is final and when the
//! superclass field is deprecated, and two lower when their erased types differ. Reported at priority 2 or less, on no line.
use super::super::idioms::called;
use super::super::statements::own_nodes;
use super::super::{Context, names, place};
use super::settle::Key;
use super::writes::{Phase, member_of};
use super::{Write, settle};
use crate::engine::finding::Finding;
use crate::engine::source::parent;
use crate::java::helpers::has_modifier;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Field, Type, flag};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub const PATTERN: &str = "MF_CLASS_MASKS_FIELD";

/// Whether an access sits in code SpotBugs does not take for part of construction.
pub fn late(context: &Context, access: Node, phase: Phase, setup: bool, known: &mut Setups) -> bool {
    let mut private = || {
        member_of(access)
            .is_some_and(|(member, _)| has_modifier(member, "private") || constructing(context, member, known))
    };
    match phase {
        Phase::Construct | Phase::Lambda => false,
        Phase::StaticInit => true,
        Phase::Method => !setup && !private(),
    }
}

/// For each class body met so far, the methods its constructors call on `this`.
pub type Setups = HashMap<usize, HashSet<String>>;

/// Whether a constructor of the class calls the method on `this`.
fn constructing(context: &Context, method: Node, known: &mut Setups) -> bool {
    let (Some(name), Some(body)) = (method.child_by_field_name("name"), parent(method)) else {
        return false;
    };
    let called = known.entry(body.id()).or_insert_with(|| {
        let constructors = place::members(body)
            .into_iter()
            .filter(|member| member.kind().ends_with("constructor_declaration"));
        let mut nodes = Vec::new();
        for constructor in constructors {
            own_nodes(constructor, &mut nodes, &mut Vec::new());
        }
        let own = |node: &Node| {
            let object = node.child_by_field_name("object");
            node.kind() == "method_invocation" && object.is_none_or(|object| object.kind() == "this")
        };
        nodes
            .into_iter()
            .filter(own)
            .filter_map(|node| context.resolver.resolve_call(node))
            .filter(|call| !call.method.is_static)
            .map(|call| called(context, &call.declaring, &call.method.name, &call.method.parameters))
            .collect()
    });
    names::around(context, name).is_some_and(|label| called.contains(&label))
}

fn visible(field: &Field) -> bool {
    field.flags & flag::STATIC == 0 && !field.is_private
}

fn constant(field: &Field) -> bool {
    field.flags & flag::FINAL != 0 && field.constant.is_some()
}

/// The superclass fields a field of a class hides.
fn hidden<'i>(index: &'i TypeIndex, info: &ClassInfo, name: &str) -> Vec<(&'i ClassInfo, &'i Field)> {
    let mut found = Vec::new();
    let mut met = HashSet::new();
    let mut above = info.superclass.as_deref();
    while let Some(parent) = above
        .filter(|parent| *parent != "java.lang.Object" && met.insert(parent.to_string()))
        .and_then(|parent| index.get_seen(parent))
    {
        let same = parent.fields.iter().filter(|field| {
            field.name == name && visible(field) && field.flags & (flag::PUBLIC | flag::PROTECTED) != 0
        });
        found.extend(same.map(|field| (parent, field)));
        above = parent.superclass.as_deref();
    }
    found
}

/// The names of the fields of a class that hide one of a superclass.
pub fn hiding<'i>(index: &'i TypeIndex, info: &'i ClassInfo) -> impl Iterator<Item = &'i String> {
    let hides = |field: &&Field| visible(field) && !hidden(index, info, &field.name).is_empty();
    info.fields.iter().filter(hides).map(|field| &field.name)
}

fn score(field: &Field, accesses: &[Write]) -> u8 {
    if constant(field) {
        return 0;
    }
    let mut counted = accesses.iter().filter(|access| !access.copy);
    let read = counted.clone().any(|access| !access.store);
    let stored = counted.clone().any(|access| access.store);
    u8::from(read) + u8::from(stored) + u8::from(counted.any(|access| access.store && access.late))
}

fn priority(own: (&Field, u8, bool), base: (&Field, u8, bool)) -> u8 {
    let (field, uses, transient) = own;
    let (hidden, used, hidden_transient) = base;
    let differ = |bits: u32| u8::from(field.flags & bits != hidden.flags & bits);
    let base = match uses + used {
        _ if uses == 0 || used == 0 => 3,
        0..=2 => 3,
        3 | 4 => 2,
        _ => 1,
    };
    let object = match &hidden.kind {
        Type::Class(name, _) => name.rsplit_once('.').is_none_or(|(package, _)| package != "java.lang"),
        Type::Array(_) => true,
        _ => false,
    };
    let lower = 2 * u8::from(field.kind != hidden.kind)
        + differ(flag::PUBLIC | flag::PROTECTED)
        + differ(flag::VOLATILE)
        + u8::from(transient != hidden_transient)
        + differ(flag::FINAL)
        + u8::from(field.flags & flag::FINAL != 0)
        + u8::from(hidden.flags & flag::DEPRECATED != 0);
    (base + lower - u8::from(object)).max(1)
}

/// What the run knows about its fields: the file each is declared in, its accesses and which are
/// `transient`, which the type index does not keep.
pub struct Run<'r> {
    pub index: &'r TypeIndex,
    pub writes: &'r HashMap<Key, Vec<Write>>,
    pub transient: &'r HashSet<Key>,
}

impl Run<'_> {
    fn uses<'f>(&self, info: &ClassInfo, field: &'f Field) -> (&'f Field, u8, bool) {
        let key = (info.name.clone(), field.name.clone());
        let accesses: &[Write] = self.writes.get(&key).map_or(&[], Vec::as_slice);
        (field, score(field, accesses), self.transient.contains(&key))
    }

    /// The findings for one field, given the file that declares each field of the run.
    pub fn masks<'q>(
        &self,
        info: &ClassInfo,
        field: &Field,
        file: impl Fn(&Key) -> Option<&'q String>,
    ) -> Vec<Finding> {
        if !visible(field) {
            return Vec::new();
        }
        let own = settle::binary(self.index, &info.name);
        let short = names::short(&own);
        let Some(declared) = file(&(info.name.clone(), field.name.clone())) else {
            return Vec::new();
        };
        hidden(self.index, info, &field.name)
            .into_iter()
            .filter(|(above, field)| {
                file(&(above.name.clone(), field.name.clone())).is_some_and(|other| other != declared)
            })
            .map(|(above, hidden)| (above, priority(self.uses(info, field), self.uses(above, hidden))))
            .filter(|(_, priority)| *priority <= 2)
            .map(|(above, priority)| {
                let base = settle::binary(self.index, &above.name);
                let shown = if above.package == info.package {
                    names::short(&base)
                } else {
                    &base
                };
                Finding {
                    file: declared.clone(),
                    line: 0,
                    column: 1,
                    rule: PATTERN.to_string(),
                    message: format!("Field {short}.{} masks field in superclass {base}", field.name),
                    symbol: Some(format!("member:{own}.{}@{shown}.{}", field.name, field.name)),
                    priority: Some(priority),
                    arguments: Some(vec![format!("{short}.{}", field.name), base.clone()]),
                    end: None,
                }
            })
            .collect()
    }
}
