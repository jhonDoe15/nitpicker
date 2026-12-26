//! What the annotations of a class, a field or a method say, by their kind.
use super::Attributes;
use super::annotations::annotation_name;
use crate::java::types::annotation_values::{KEPT, KEPT_SIMPLE};
use crate::java::types::classfile::Input;
use crate::java::types::guards::GUARDED_BY;
use crate::java::types::model::{STARTERS, flag};

/// Stands in the annotations of a class file for JSR-305 `@Nonnull(when = MAYBE | UNKNOWN | NEVER)`: read back as
/// `model::NONNULL_MAYBE`.
const NONNULL_MAYBE_DESCRIPTOR: &[u8] = b"Ljavax/annotation/Nonnull#maybe;";

/// Stand in for the element types a JSR-305 `@TypeQualifierDefault` lists, read back as `model::DEFAULT_PARAMETERS`
/// and `model::DEFAULT_RESULTS`.
const DEFAULT_PARAMETERS_DESCRIPTOR: &[u8] = b"Ljavax/annotation/meta/TypeQualifierDefault#PARAMETER;";
const DEFAULT_RESULTS_DESCRIPTOR: &[u8] = b"Ljavax/annotation/meta/TypeQualifierDefault#METHOD;";

impl<'a> Attributes<'a> {
    pub(super) fn annotation(&mut self, input: &mut Input<'a>) -> Option<()> {
        let begin = input.reader.at;
        let (_, text) = input.read_annotation()?;
        input.reader.at = begin;
        let kind = input.annotation(&mut self.targets, &mut self.marks)?;
        let after = input.reader.at;
        self.elements(input, kind, begin)?;
        if kept_kind(kind) {
            input.reader.at = begin;
            self.kept.extend(input.kept_annotation());
        }
        input.reader.at = after;
        if kind == b"Lcom/google/errorprone/annotations/DoNotMock;" {
            self.do_not_mock = Some(text);
        }
        self.deprecated |= kind == b"Ljava/lang/Deprecated;";
        self.marks |= annotation_name(kind).map_or(0, |name| flag::of_annotation(&name));
        self.starts |= kind.ends_with(b"/Initializer;") || starter(kind);
        self.nullable |= is_nullable(kind);
        self.check_for_null |= matches!(
            kind,
            b"Ljavax/annotation/CheckForNull;" | b"Ledu/umd/cs/findbugs/annotations/CheckForNull;"
        );
        if kind.windows(4).any(|part| part == b"Null") && kind != b"Ljavax/annotation/Nullable;" {
            self.nickname = Some(kind);
        }
        self.annotations.push(kind);
        Some(())
    }

    /// Reads what the elements of the annotation at `begin` say, for the kinds where that counts.
    fn elements(&mut self, input: &mut Input<'a>, kind: &[u8], begin: usize) -> Option<()> {
        match kind {
            b"Lcom/google/errorprone/annotations/Immutable;" => input.elements(begin, |input, name| {
                strings(input, name, b"containerOf", &mut self.held)
            }),
            b"Lcom/google/errorprone/annotations/IncompatibleModifiers;" => {
                input.elements(begin, |input, name| modifiers(input, name, &mut self.incompatible))
            }
            b"Lcom/google/errorprone/annotations/RequiredModifiers;" => {
                input.elements(begin, |input, name| modifiers(input, name, &mut self.required))
            }
            b"Ljava/lang/Deprecated;" => input.elements(begin, |input, name| {
                flag_of(input, name, b"forRemoval", &mut self.removal)
            }),
            b"Lcom/google/inject/Inject;" => input.elements(begin, |input, name| {
                flag_of(input, name, b"optional", &mut self.optional)
            }),
            b"Ljavax/annotation/Nonnull;" => self.nonnull(input, begin),
            b"Ljavax/annotation/meta/TypeQualifierDefault;" => {
                input.elements(begin, |input, name| self.qualifier_default(input, name))
            }
            b"Lorg/mockito/Mock;" => {
                self.mock = true;
                input.elements(begin, |_, name| {
                    self.mock &= name != Some(b"answer");
                    Some(false)
                })
            }
            _ if kind.ends_with(b"/Contract;") => input.elements(begin, |input, name| {
                flag_of_tag(input, name, (b"value", b's'), &mut self.contract)
            }),
            _ if annotation_name(kind).is_some_and(|name| GUARDED_BY.contains(&name.as_str())) => {
                input.elements(begin, |input, name| strings(input, name, b"value", &mut self.guards))
            }
            _ => Some(()),
        }
    }

    fn nonnull(&mut self, input: &mut Input<'a>, begin: usize) -> Option<()> {
        let mut maybe = false;
        input.elements(begin, |input, name| {
            if name != Some(b"when") || input.tagged(b'e')?.is_none() {
                return Some(false);
            }
            maybe = !matches!(input.pool.utf8(input.reader.u2()?), Some(b"ALWAYS"));
            Some(true)
        })?;
        if maybe {
            self.annotations.push(NONNULL_MAYBE_DESCRIPTOR);
        }
        Some(())
    }

    fn qualifier_default(&mut self, input: &mut Input<'a>, name: Option<&[u8]>) -> Option<bool> {
        let Some(count) = (if name == Some(b"value") {
            input.tagged(b'[')?
        } else {
            None
        }) else {
            return Some(false);
        };
        for _ in 0..count {
            input.tagged(b'e')??;
            match input.pool.utf8(input.reader.u2()?) {
                Some(b"PARAMETER") => self.annotations.push(DEFAULT_PARAMETERS_DESCRIPTOR),
                Some(b"METHOD") => self.annotations.push(DEFAULT_RESULTS_DESCRIPTOR),
                _ => {}
            }
        }
        Some(true)
    }

    pub(super) fn parameter_annotations(&mut self, input: &mut Input<'a>) -> Option<()> {
        let count = input.reader.u1()? as usize;
        self.annotated_parameters = self.annotated_parameters.max(count);
        let length = self.parameter_annotations.len().max(count);
        self.parameter_annotations.resize(length, Vec::new());
        self.parameter_kept.resize(length, Vec::new());
        for at in 0..count {
            for _ in 0..input.reader.u2()? {
                self.parameter_annotation(input, at)?;
            }
        }
        Some(())
    }

    fn parameter_annotation(&mut self, input: &mut Input<'a>, at: usize) -> Option<()> {
        let begin = input.reader.at;
        let kind = input.pool.utf8(input.reader.u2()?)?;
        input.reader.at = begin;
        if kept_kind(kind) {
            self.parameter_kept[at].extend(input.kept_annotation());
        } else {
            input.skip_annotation()?;
        }
        if is_nullable(kind) && at < 64 {
            self.nullable_parameters |= 1 << at;
        }
        self.parameter_annotations[at].push(kind);
        Some(())
    }
}

/// Reads the strings of the element with the wanted name.
fn strings(input: &mut Input, name: Option<&[u8]>, wanted: &[u8], into: &mut Vec<u16>) -> Option<bool> {
    let is_wanted = name == Some(wanted);
    if is_wanted {
        input.element_strings(into)?;
    }
    Some(is_wanted)
}

/// Reads the constant of the element with the wanted name and tag.
fn flag_of_tag(
    input: &mut Input,
    name: Option<&[u8]>,
    (wanted, tag): (&[u8], u8),
    into: &mut Option<u16>,
) -> Option<bool> {
    let found = if name == Some(wanted) { input.tagged(tag)? } else { None };
    *into = found.or(*into);
    Some(found.is_some())
}

fn flag_of(input: &mut Input, name: Option<&[u8]>, wanted: &[u8], into: &mut Option<u16>) -> Option<bool> {
    flag_of_tag(input, name, (wanted, b'Z'), into)
}

/// Reads the names of `value` and `modifier`.
fn modifiers<'a>(input: &mut Input<'a>, name: Option<&[u8]>, into: &mut [Vec<&'a [u8]>; 2]) -> Option<bool> {
    let slot = match name {
        Some(b"value") => 0,
        Some(b"modifier") => 1,
        _ => return Some(false),
    };
    input.enum_names(&mut into[slot])?;
    Some(true)
}

fn is_nullable(kind: &[u8]) -> bool {
    kind.ends_with(b"/Nullable;") || kind.ends_with(b"/CheckForNull;") || kind.ends_with(b"/ParametricNullness;")
}

fn starter(descriptor: &[u8]) -> bool {
    let named = descriptor.strip_prefix(b"L").and_then(|rest| rest.strip_suffix(b";"));
    named.is_some_and(|named| {
        STARTERS.iter().any(|known| {
            known.len() == named.len()
                && known
                    .bytes()
                    .zip(named)
                    .all(|(a, b)| a == *b || a == b'.' && *b == b'/')
        })
    })
}

/// Whether an annotation descriptor names one of `annotation_values::KEPT`.
fn kept_kind(descriptor: &[u8]) -> bool {
    let named = descriptor.strip_prefix(b"L").and_then(|rest| rest.strip_suffix(b";"));
    let simple = |named: &[u8]| {
        named
            .rsplit(|byte| *byte == b'/' || *byte == b'$')
            .next()
            .is_some_and(|last| KEPT_SIMPLE.iter().any(|known| known.as_bytes() == last))
    };
    named.is_some_and(|named| {
        simple(named)
            || KEPT.iter().any(|known| {
                known.len() == named.len()
                    && known
                        .bytes()
                        .zip(named)
                        .all(|(a, b)| a == *b || a == b'.' && *b == b'/')
            })
    })
}
