//! What the type annotations of fields and methods say, read once the inner classes are known.
use super::{FieldMarks, MethodMarks};
use crate::java::types::classfile::ClassReader;
use crate::java::types::classfile::signature::{Signature, show_parameters};
use crate::java::types::model::{Field, Method, flag};
use crate::java::types::typemarks::{self, Inner, Mark};

impl ClassReader<'_> {
    pub(in crate::java::types::classfile) fn mark_members(&mut self, inner: &Inner) {
        for later in std::mem::take(&mut self.field_marks) {
            mark_field(&mut self.class.fields[later.at], &later, inner);
        }
        let is_enum = self.class.flags & flag::ENUM != 0;
        let is_inner = inner.contains(self.internal);
        let shift = if is_enum { 2 } else { usize::from(is_inner) };
        let outer = self.internal.rsplit_once('$').filter(|_| is_inner && !is_enum);
        let first = outer.map(|(outer, _)| format!("(L{outer};"));
        for later in std::mem::take(&mut self.method_marks) {
            let method = &mut self.class.methods[later.at];
            mark_method(method, &later, inner, shift);
            let starts = |first: &String| later.member.descriptor.starts_with(first.as_bytes());
            if later.member.name == b"<init>" && first.as_ref().is_some_and(starts) {
                drop_enclosing_instance(method, later.signature);
            }
        }
    }
}

pub(super) fn immutable_type_parameters(marks: &[Mark]) -> Vec<u8> {
    let mut found: Vec<u8> = marks
        .iter()
        .filter(|mark| mark.target == 0x01 && mark.name == flag::IMMUTABLE_PARAMETER_NAME)
        .map(|mark| mark.index)
        .collect();
    found.dedup();
    found
}

fn mark_field(field: &mut Field, later: &FieldMarks, inner: &Inner) {
    field.type_marks = later
        .marks
        .iter()
        .filter(|mark| mark.target == typemarks::FIELD && typemarks::direct(mark, later.descriptor, inner))
        .map(|mark| mark.name.clone())
        .collect();
    if field.type_marks.iter().any(|name| typemarks::nullable(name)) {
        field.flags |= flag::NULLABLE;
    }
}

/// Takes the nullness NullAway reads from a method's type annotations, and prints its parameters with them.
fn mark_method(method: &mut Method, later: &MethodMarks, inner: &Inner, shift: usize) {
    let marks = &later.marks;
    if marks.is_empty() {
        return;
    }
    let (parameters, result) = typemarks::descriptor_parts(later.member.descriptor);
    let shift = if method.name == "<init>" { shift } else { 0 };
    let is_result = |mark: &&Mark| mark.target == typemarks::RESULT && typemarks::direct(mark, result, inner);
    method.detail.result_marks = marks.iter().filter(is_result).map(|mark| mark.name.clone()).collect();
    for mark in marks.iter().filter(|mark| typemarks::nullable(&mark.name)) {
        if is_result(&mark) {
            method.flags |= flag::NULLABLE;
        } else if mark.target == typemarks::PARAMETER {
            mark_parameter(method, mark, (&parameters, usize::from(mark.index) + shift), inner);
        }
    }
    method.detail.nullable_types = marks
        .iter()
        .filter(|mark| typemarks::shown_nullable(mark))
        .map(|mark| (mark.index, mark.path.clone()))
        .collect();
    method.detail.nullness_marks = typemarks::marked_parameters(marks, 0x01, 0x12)
        || typemarks::marked_parameters(marks, typemarks::RESULT, typemarks::PARAMETER);
    method.detail.parameter_marks = marks.iter().any(|mark| mark.target == typemarks::PARAMETER);
    if method.name != "<init>" && method.detail.parameter_marks {
        method.detail.marked =
            typemarks::shown_parameters(later.written, method.varargs, marks, inner).unwrap_or_default();
    }
}

/// A variable arity parameter is marked for its elements, and the array itself gets its own flag.
fn mark_parameter(method: &mut Method, mark: &Mark, (parameters, at): (&[&[u8]], usize), inner: &Inner) {
    if at >= 64 || at >= parameters.len() {
        return;
    }
    let spread = method.varargs && at + 1 == parameters.len();
    let is_direct = typemarks::direct(mark, parameters[at], inner);
    if spread && is_direct {
        method.flags |= flag::NULLABLE_VARARGS;
    } else if (spread && typemarks::elements(mark)) || is_direct {
        method.nullable_parameters |= 1 << at;
    }
}

/// A constructor of an inner class takes the enclosing instance first, which the source never writes; its generic
/// signature, declaration annotations and type annotations already leave it out.
fn drop_enclosing_instance(method: &mut Method, signature: Option<&[u8]>) {
    let count = method.parameters.len();
    method.parameters.remove(0);
    let generic = signature
        .and_then(|text| Signature::new(text).method())
        .filter(|(_, listed, _)| listed.len() + 1 == count);
    if let Some((type_parameters, listed, _)) = generic {
        method.generic_parameters = listed;
        method.type_bounds = type_parameters.iter().map(|(_, bound)| bound.clone()).collect();
        method.type_parameters = type_parameters.into_iter().map(|(name, _)| name).collect();
        method.shown = signature
            .and_then(|text| show_parameters(text, method.varargs))
            .unwrap_or_default();
    } else {
        method.generic_parameters.remove(0);
        method.shown = method
            .shown
            .split_once(',')
            .map_or_else(String::new, |(_, rest)| rest.to_string());
    }
    drop_first(&mut method.names, count);
    drop_first(&mut method.detail.parameter_annotations, count);
    drop_first(&mut method.detail.parameter_kept, count);
    method.nullable_parameters >>= 1;
}

/// Drops the entry of the first parameter from a list that has one for each.
fn drop_first<T>(listed: &mut Vec<T>, count: usize) {
    if listed.len() == count {
        listed.remove(0);
    }
}
