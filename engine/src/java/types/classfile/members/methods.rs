//! The methods of a class file.
use super::{MethodMarks, RawMember, guard_strings, member_flags, names, text};
use crate::java::types::classfile::attributes::{Attributes, local_names};
use crate::java::types::classfile::signature::{Signature, has_bounded, show_parameters};
use crate::java::types::classfile::{ACC_ABSTRACT, ACC_VARARGS, ClassReader, Input};
use crate::java::types::model::{BoundedMember, Detail, Method, MethodParts, Type, setter_name};

/// The types of a method: erased, and as its signature gives them.
struct Types {
    parameters: Vec<Type>,
    returns: Type,
    throws: Vec<Type>,
    /// Only for a signature with as many parameters as the descriptor.
    generic: Option<(Vec<(String, Type)>, Vec<Type>, Type)>,
    linked_bounds: bool,
    outer_arguments: Option<Vec<Type>>,
}

impl Types {
    fn read(input: &Input, member: &RawMember, found: &Attributes) -> Option<Types> {
        let (_, parameters, returns) = Signature::new(member.descriptor).method()?;
        let mut throws = found
            .exceptions
            .iter()
            .filter_map(|class| input.pool.class(*class))
            .map(|name| Type::class(&name))
            .collect::<Vec<_>>();
        let mut linked_bounds = false;
        let mut outer_arguments = Some(Vec::new());
        let generic = found.signature.and_then(|text| {
            let mut reader = Signature::new(text);
            let read = reader.method()?;
            linked_bounds = reader.linked_bounds;
            let listed = reader.throws();
            if listed.len() == throws.len() {
                throws = listed;
            }
            outer_arguments = Some(reader.outer_arguments);
            Some(read)
        });
        let fits = generic
            .as_ref()
            .is_none_or(|(_, generic, _)| generic.len() == parameters.len());
        if found.signature.is_some() && (generic.is_none() || !fits) {
            outer_arguments = None;
        }
        Some(Types {
            generic: generic.filter(|_| fits),
            parameters,
            returns,
            throws,
            linked_bounds,
            outer_arguments,
        })
    }
}

impl<'a> ClassReader<'a> {
    pub(in crate::java::types::classfile) fn read_methods(&mut self, input: &mut Input<'a>) -> Option<()> {
        let returns_own = format!(")L{};", self.internal);
        for _ in 0..input.reader.u2()? {
            let member = RawMember::read(input)?;
            self.class.setter_like |= !member.is_static()
                && std::str::from_utf8(member.name).is_ok_and(setter_name)
                && !member.descriptor.ends_with(returns_own.as_bytes());
            let found = self.member_attributes(input)?;
            if member.is_synthetic() {
                continue;
            }
            if !member.is_private() && member.name != b"<clinit>" {
                self.add_method(input, member, found)?;
            } else if member.is_private() && member.name.first() != Some(&b'<') {
                self.class.hidden.push(member.hidden(Some(self.class.methods.len())));
            }
        }
        Some(())
    }

    fn add_method(&mut self, input: &Input<'a>, member: RawMember<'a>, mut found: Attributes<'a>) -> Option<()> {
        let types = Types::read(input, &member, &found)?;
        self.class
            .bounded_members
            .extend(bounded_method(&member, &found, &types.parameters));
        let signature = found.signature;
        let marks = std::mem::take(&mut found.type_marks);
        let written = signature
            .filter(|_| types.generic.is_some())
            .unwrap_or(member.descriptor);
        let detail = Detail {
            access: member.access & 0x0d3f,
            annotations: names(&found.annotations),
            guards: guard_strings(&found.guards, input),
            parameter_annotations: found.parameter_annotations.iter().map(|listed| names(listed)).collect(),
            kept: std::mem::take(&mut found.kept),
            parameter_kept: std::mem::take(&mut found.parameter_kept),
            immutable_type_parameters: super::marks::immutable_type_parameters(&marks),
            halts: found.halts,
            linked_bounds: types.linked_bounds,
            outer_arguments: types.outer_arguments.clone(),
            ..Detail::default()
        };
        let mut parts = method_parts(input, &member, (types, &found), (written, detail));
        if self.parameter_names == super::super::ParameterNames::Synthetic {
            parts.names = (0..parts.parameters.len()).map(|at| format!("arg{at}")).collect();
        }
        self.method_marks.push(MethodMarks {
            at: self.class.methods.len(),
            marks,
            member,
            signature,
            written,
        });
        self.class.methods.push(Method::from(parts));
        Some(())
    }
}

fn method_parts(
    input: &Input,
    member: &RawMember,
    (types, found): (Types, &Attributes),
    (written, detail): (&[u8], Detail),
) -> MethodParts {
    let varargs = member.access & ACC_VARARGS != 0;
    let nullable_parameters = nullable_parameters(found, types.parameters.len());
    let (type_parameters, generic_parameters, generic_returns) = types
        .generic
        .unwrap_or_else(|| (Vec::new(), types.parameters.clone(), types.returns.clone()));
    MethodParts {
        name: text(member.name),
        parameters: types.parameters,
        returns: types.returns,
        generic_parameters,
        generic_returns,
        type_bounds: type_parameters.iter().map(|(_, bound)| bound.clone()).collect(),
        type_parameters: type_parameters.into_iter().map(|(name, _)| name).collect(),
        package_private: member.access & 0x0007 == 0,
        is_abstract: member.access & ACC_ABSTRACT != 0,
        is_static: member.is_static(),
        is_private: false,
        varargs,
        flags: member_flags(member.access, found),
        throws: types.throws,
        names: parameter_names(input, member, found),
        detail,
        shown: show_parameters(written, varargs).unwrap_or_default(),
        nullable_parameters,
        contract: found
            .contract
            .and_then(|index| input.pool.utf8(index))
            .map_or_default(text),
        starts: found.starts,
    }
}

/// The types of a method with the kind of their wildcard bounds, when one has any.
fn bounded_method(member: &RawMember, found: &Attributes, parameters: &[Type]) -> Option<BoundedMember> {
    let (_, listed, kind) = Signature::with_bounds(found.signature?)?.method()?;
    if listed.len() != parameters.len() {
        return None;
    }
    let in_parameters = listed.iter().any(has_bounded);
    (in_parameters || has_bounded(&kind)).then(|| BoundedMember {
        name: text(member.name),
        parameters: Some(parameters.to_vec()),
        kind,
        formals: if in_parameters { listed } else { Vec::new() },
    })
}

fn parameter_names(input: &Input, member: &RawMember, found: &Attributes) -> Vec<String> {
    if found.names.is_empty() {
        return local_names(&found.locals, member.descriptor, member.is_static(), &input.pool);
    }
    found
        .names
        .iter()
        .filter_map(|name| input.pool.utf8(*name))
        .map(text)
        .collect()
}

/// A compiler may leave out annotations for the parameters it adds in front, so the bits move by what is missing.
fn nullable_parameters(found: &Attributes, count: usize) -> u64 {
    if found.annotated_parameters == 0 {
        return 0;
    }
    found.nullable_parameters << count.saturating_sub(found.annotated_parameters).min(63)
}
