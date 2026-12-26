//! The attributes of a class, a field or a method.
use super::Input;
use super::signature::Signature;
use crate::java::types::annotation_values::Kept;
use crate::java::types::model::{Type, flag};
use crate::java::types::typemarks::Mark;
pub(super) use annotations::annotation_name;
use code::always_throws;
pub(super) use code::local_names;

mod annotations;
mod code;
mod kinds;

/// Stand in the annotations of a member for what javac reads about its deprecation beyond `@Deprecated`, read back
/// as `model::DEPRECATED_FOR_REMOVAL` and `model::DEPRECATED_BY_TAG`.
const DEPRECATED_FOR_REMOVAL_DESCRIPTOR: &[u8] = b"Ljava/lang/Deprecated#forRemoval;";
const DEPRECATED_BY_TAG_DESCRIPTOR: &[u8] = b"Ljava/lang/Deprecated#tag;";

#[derive(Default)]
pub(super) struct Attributes<'a> {
    pub(super) check_for_null: bool,
    pub(super) nickname: Option<&'a [u8]>,
    pub(super) signature: Option<&'a [u8]>,
    pub(super) constant: Option<u16>,
    pub(super) deprecated: bool,
    pub(super) nullable: bool,
    pub(super) record: bool,
    pub(super) permitted: Option<Vec<u16>>,
    /// For a record: the generic type of each component, in order.
    pub(super) components: Option<Vec<Type>>,
    pub(super) inner: Vec<(u16, u16)>,
    pub(super) exceptions: Vec<u16>,
    pub(super) names: Vec<u16>,
    /// From the code of a method: the name of each local variable that lives from the first instruction, by slot.
    pub(super) locals: Vec<(u16, u16)>,
    /// From the code of a method: no instruction returns and one throws (see `always_throws`).
    pub(super) halts: bool,
    pub(super) marks: u32,
    /// Constant pool entries of the strings in `containerOf` of `@Immutable`.
    pub(super) held: Vec<u16>,
    /// Constant names listed by `@IncompatibleModifiers`: those of `value`, then those of `modifier`.
    pub(super) incompatible: [Vec<&'a [u8]>; 2],
    /// Constant names listed by `@RequiredModifiers`: those of `value`, then those of `modifier`.
    pub(super) required: [Vec<&'a [u8]>; 2],
    /// Positions of the type parameters with `@ImmutableTypeParameter`.
    pub(super) strict: Vec<u8>,
    pub(super) annotations: Vec<&'a [u8]>,
    /// Constant pool entries of the strings in the `value` of the `@GuardedBy` annotations.
    pub(super) guards: Vec<u16>,
    /// Constant pool index of the value of `optional` on `@Inject`.
    pub(super) optional: Option<u16>,
    /// The constant pool entry of the `forRemoval` element of `@Deprecated`.
    pub(super) removal: Option<u16>,
    /// Carries a `Deprecated` attribute.
    pub(super) tagged: bool,
    pub(super) parameter_annotations: Vec<Vec<&'a [u8]>>,
    pub(super) targets: Option<u16>,
    pub(super) annotated_parameters: usize,
    pub(super) nullable_parameters: u64,
    pub(super) contract: Option<u16>,
    pub(super) starts: bool,
    /// `@DoNotMock` on the class: the constant pool index of its value, when it has one.
    pub(super) do_not_mock: Option<Option<u16>>,
    pub(super) type_marks: Vec<Mark>,
    /// `@org.mockito.Mock` without an explicit `answer`.
    pub(super) mock: bool,
    /// The annotations of `annotation_values::KEPT`, with their element values.
    pub(super) kept: Vec<Kept>,
    pub(super) parameter_kept: Vec<Vec<Kept>>,
}

impl<'a> Input<'a> {
    pub(super) fn attributes(&mut self) -> Option<Attributes<'a>> {
        let mut found = Attributes::default();
        for _ in 0..self.reader.u2()? {
            let name = self.pool.utf8(self.reader.u2()?)?;
            let length = self.reader.u4()? as usize;
            let end = self.reader.at + length;
            found.read(self, name, length)?;
            self.reader.at = end;
            if end > self.reader.data.len() {
                return None;
            }
        }
        if found.removal.is_some_and(|index| self.pool.is_true(index)) {
            found.annotations.push(DEPRECATED_FOR_REMOVAL_DESCRIPTOR);
        }
        if found.tagged && !found.deprecated {
            found.annotations.push(DEPRECATED_BY_TAG_DESCRIPTOR);
        }
        Some(found)
    }

    fn indexes(&mut self) -> Option<Vec<u16>> {
        (0..self.reader.u2()?).map(|_| self.reader.u2()).collect()
    }
}

impl<'a> Attributes<'a> {
    fn read(&mut self, input: &mut Input<'a>, name: &[u8], length: usize) -> Option<()> {
        match name {
            b"Signature" if length == 2 => self.signature = input.pool.utf8(input.reader.u2()?),
            b"Deprecated" => self.tagged = true,
            b"ConstantValue" if length == 2 => self.constant = Some(input.reader.u2()?),
            b"RuntimeVisibleAnnotations" | b"RuntimeInvisibleAnnotations" => {
                for _ in 0..input.reader.u2()? {
                    self.annotation(input)?;
                }
            }
            b"RuntimeVisibleParameterAnnotations" | b"RuntimeInvisibleParameterAnnotations" => {
                self.parameter_annotations(input)?;
            }
            b"RuntimeVisibleTypeAnnotations" => self.type_annotations(input, true)?,
            b"RuntimeInvisibleTypeAnnotations" => self.type_annotations(input, false)?,
            b"PermittedSubclasses" => self.permitted = Some(input.indexes()?),
            b"InnerClasses" => {
                for _ in 0..input.reader.u2()? {
                    let class = input.reader.u2()?;
                    input.reader.skip(4)?;
                    self.inner.push((class, input.reader.u2()?));
                }
            }
            b"MethodParameters" => {
                for _ in 0..input.reader.u1()? {
                    self.names.push(input.reader.u2()?);
                    input.reader.skip(2)?;
                }
            }
            b"Code" => self.code(input)?,
            b"Exceptions" => self.exceptions = input.indexes()?,
            b"Record" => self.components(input)?,
            _ => {}
        }
        Some(())
    }

    fn type_annotations(&mut self, input: &mut Input, visible: bool) -> Option<()> {
        for _ in 0..input.reader.u2()? {
            let Some(mark) = input.type_annotation() else {
                break;
            };
            if visible && mark.target == 0x00 && mark.name == flag::IMMUTABLE_PARAMETER_NAME {
                self.strict.push(mark.index);
            }
            self.type_marks.push(mark);
        }
        Some(())
    }

    fn code(&mut self, input: &mut Input) -> Option<()> {
        input.reader.skip(4)?;
        let length = input.reader.u4()? as usize;
        let code = input.reader.data.get(input.reader.at..input.reader.at + length);
        self.halts = code.is_some_and(always_throws);
        input.reader.skip(length)?;
        let handlers = input.reader.u2()? as usize;
        input.reader.skip(handlers * 8)?;
        for _ in 0..input.reader.u2()? {
            let inner = input.pool.utf8(input.reader.u2()?).unwrap_or_default();
            let size = input.reader.u4()? as usize;
            let end = input.reader.at + size;
            if inner == b"LocalVariableTable" {
                self.local_variables(input)?;
            }
            input.reader.at = end;
        }
        Some(())
    }

    fn local_variables(&mut self, input: &mut Input) -> Option<()> {
        for _ in 0..input.reader.u2()? {
            let start = input.reader.u2()?;
            input.reader.skip(2)?;
            let name = input.reader.u2()?;
            input.reader.skip(2)?;
            let slot = input.reader.u2()?;
            if start == 0 {
                self.locals.push((slot, name));
            }
        }
        Some(())
    }

    fn components(&mut self, input: &mut Input) -> Option<()> {
        self.record = true;
        let mut listed = Vec::new();
        for _ in 0..input.reader.u2()? {
            input.reader.skip(2)?;
            let descriptor = input.pool.utf8(input.reader.u2()?)?;
            let text = input.attributes()?.signature.unwrap_or(descriptor);
            listed.push(Signature::new(text).kind()?);
        }
        self.components = Some(listed);
        Some(())
    }
}
