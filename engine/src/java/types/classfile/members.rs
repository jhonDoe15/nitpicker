//! The fields and methods of a class file.
use super::attributes::{Attributes, annotation_name};
use super::signature::{Signature, has_bounded};
use super::{ACC_ENUM, ACC_PRIVATE, ACC_STATIC, ACC_SYNTHETIC, ClassReader, Input, dotted};
use crate::java::types::guards::Expr;
use crate::java::types::model::{BoundedMember, Field, Hidden, flag};
use crate::java::types::typemarks::Mark;

mod marks;
mod methods;

/// A field or a method as the class file holds it.
pub(super) struct Member<'a> {
    pub(super) access: u16,
    pub(super) name: &'a [u8],
    pub(super) descriptor: &'a [u8],
}

impl<'a> Member<'a> {
    fn read(input: &mut Input<'a>) -> Option<Member<'a>> {
        Some(Member {
            access: input.reader.u2()?,
            name: input.pool.utf8(input.reader.u2()?)?,
            descriptor: input.pool.utf8(input.reader.u2()?)?,
        })
    }

    fn is_static(&self) -> bool {
        self.access & ACC_STATIC != 0
    }

    fn is_private(&self) -> bool {
        self.access & ACC_PRIVATE != 0
    }

    fn is_synthetic(&self) -> bool {
        self.access & ACC_SYNTHETIC != 0
    }

    /// A private member. `before` is given for a method.
    fn hidden(&self, before: Option<usize>) -> Hidden {
        Hidden {
            name: text(self.name),
            descriptor: text(self.descriptor),
            is_static: self.is_static(),
            is_method: before.is_some(),
            before: before.unwrap_or(0),
        }
    }
}

/// A field whose type annotations wait until the inner classes are known.
pub(super) struct FieldMarks<'a> {
    at: usize,
    marks: Vec<Mark>,
    descriptor: &'a [u8],
}

pub(super) struct MethodMarks<'a> {
    at: usize,
    marks: Vec<Mark>,
    member: Member<'a>,
    signature: Option<&'a [u8]>,
    /// The signature when it has as many parameters as the descriptor, else the descriptor.
    written: &'a [u8],
}

impl<'a> ClassReader<'a> {
    /// Reads the fields and gives how many of them are enum constants.
    pub(super) fn read_fields(&mut self, input: &mut Input<'a>) -> Option<u32> {
        let mut enum_constants = 0;
        for _ in 0..input.reader.u2()? {
            let member = Member::read(input)?;
            enum_constants += u32::from(member.access & ACC_ENUM != 0);
            let found = self.member_attributes(input)?;
            if member.is_synthetic() {
                continue;
            }
            if member.is_private() {
                self.class.hidden.push(member.hidden(None));
            } else {
                self.add_field(input, &member, found)?;
            }
        }
        Some(enum_constants)
    }

    fn member_attributes(&mut self, input: &mut Input<'a>) -> Option<Attributes<'a>> {
        let found = input.attributes()?;
        let nickname = found
            .nickname
            .and_then(|text| std::str::from_utf8(text).ok())
            .map(|text| dotted(text.trim_start_matches('L').trim_end_matches(';')));
        let known = &mut self.class.null_nicknames;
        known.extend(nickname.filter(|name| !known.contains(name)));
        Some(found)
    }

    fn add_field(&mut self, input: &Input<'a>, member: &Member<'a>, mut found: Attributes<'a>) -> Option<()> {
        let kind = Signature::new(member.descriptor).kind()?;
        let generic = found.signature.and_then(|text| Signature::new(text).kind());
        self.class.bounded_members.extend(bounded_field(member, &found));
        self.field_marks.push(FieldMarks {
            at: self.class.fields.len(),
            marks: std::mem::take(&mut found.type_marks),
            descriptor: member.descriptor,
        });
        let mut annotations = names(&found.annotations);
        if found.optional.is_some_and(|index| input.pool.is_true(index)) {
            annotations.push("com.google.inject.Inject#optional".to_string());
        }
        let constant = found.constant;
        let is_fixed = constant.is_some() && member.is_static();
        self.class.fields.push(Field {
            name: text(member.name),
            generic: generic.unwrap_or_else(|| kind.clone()),
            kind,
            constant: constant.and_then(|index| input.pool.text(index, member.descriptor == b"Z")),
            number: constant.and_then(|index| input.pool.number(index)),
            strict: is_fixed,
            fixed: is_fixed.then(Vec::new),
            is_private: false,
            mock: found.mock,
            annotations,
            guards: guard_strings(&found.guards, input),
            folded: None,
            null_constant: false,
            type_marks: Vec::new(),
            flags: member_flags(member.access, &found)
                | flags_of(member.access, &[(0x0040, flag::VOLATILE), (ACC_ENUM, flag::ENUM)]),
        });
        Some(())
    }
}

/// The type of a field with the kind of its wildcard bounds, when it has any.
fn bounded_field(member: &Member, found: &Attributes) -> Option<BoundedMember> {
    let kind = Signature::with_bounds(found.signature?)?.kind().filter(has_bounded)?;
    Some(BoundedMember {
        name: text(member.name),
        parameters: None,
        kind,
        formals: Vec::new(),
    })
}

pub(super) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The names of the annotations with those descriptors.
pub(super) fn names(descriptors: &[&[u8]]) -> Vec<String> {
    descriptors.iter().filter_map(|kind| annotation_name(kind)).collect()
}

/// The distinct strings at those constant pool entries.
fn guard_strings(entries: &[u16], input: &Input) -> Vec<Expr> {
    let mut found = Vec::new();
    for guard in entries.iter().filter_map(|entry| input.pool.utf8(*entry)) {
        let guard = Expr::Str(text(guard));
        if !found.contains(&guard) {
            found.push(guard);
        }
    }
    found
}

/// The model's flags for the access flags that are set.
pub(super) fn flags_of(access: u16, pairs: &[(u16, u32)]) -> u32 {
    pairs
        .iter()
        .filter(|(mask, _)| access & mask != 0)
        .fold(0, |bits, (_, bit)| bits | bit)
}

pub(super) fn member_flags(access: u16, found: &Attributes) -> u32 {
    let written = flags_of(
        access,
        &[
            (0x0010, flag::FINAL),
            (0x0001, flag::PUBLIC),
            (0x0004, flag::PROTECTED),
            (0x0008, flag::STATIC),
            (0x0400, flag::ABSTRACT),
        ],
    );
    [
        (found.deprecated, flag::DEPRECATED),
        (found.nullable, flag::NULLABLE),
        (found.check_for_null, flag::CHECK_FOR_NULL),
        (found.nickname.is_some(), flag::MAYBE_CHECK_FOR_NULL),
    ]
    .iter()
    .filter(|(is_set, _)| *is_set)
    .fold(found.marks | written, |bits, (_, bit)| bits | bit)
}
