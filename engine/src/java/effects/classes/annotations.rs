//! `classes/Annotations.java`: the annotations on a class, field or method, and the values written on them, read
//! the way the Java pass reads ASM's `AnnotationNode`.
use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::{ClassFile, Field, Method};

/// A class, field or method with its visible and invisible annotations.
pub trait Annotated {
    fn visible(&self) -> &[Annotation];
    fn invisible(&self) -> &[Annotation];

    /// `Annotations.find` on this member.
    fn annotation(&self, desc: &str) -> Option<&Annotation> {
        find(desc, self.visible(), self.invisible())
    }

    /// `Annotations.findAny` on this member.
    fn any_annotation(&self, descs: &[&str]) -> Option<&Annotation> {
        find_any(descs, self.visible(), self.invisible())
    }

    /// Every annotation, visible ones first, as `Annotations.lists` gives them.
    fn annotations(&self) -> impl Iterator<Item = &Annotation> {
        self.visible().iter().chain(self.invisible())
    }
}

macro_rules! annotated {
    ($($kind:ty),*) => {$(
        impl Annotated for $kind {
            fn visible(&self) -> &[Annotation] {
                &self.visible_annotations
            }

            fn invisible(&self) -> &[Annotation] {
                &self.invisible_annotations
            }
        }
    )*};
}

annotated!(ClassFile, Field, Method);

/// `Annotations.find`: the first annotation of the type, visible ones first.
pub fn find<'a>(desc: &str, visible: &'a [Annotation], invisible: &'a [Annotation]) -> Option<&'a Annotation> {
    visible
        .iter()
        .chain(invisible)
        .find(|annotation| &*annotation.desc == desc)
}

/// `Annotations.findAny`: the annotation of the first type in `descs` that is present.
pub fn find_any<'a>(descs: &[&str], visible: &'a [Annotation], invisible: &'a [Annotation]) -> Option<&'a Annotation> {
    descs.iter().find_map(|desc| find(desc, visible, invisible))
}

/// `Annotations.value`: the first value written for the element.
pub fn value<'a>(annotation: Option<&'a Annotation>, name: &str) -> Option<&'a Element> {
    annotation?
        .values
        .iter()
        .find(|(element, _)| &**element == name)
        .map(|(_, value)| value)
}

/// ASM's `Type.getInternalName` of a type descriptor: the class name of an object type, the descriptor otherwise.
pub fn internal_name(desc: &str) -> &str {
    desc.strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .unwrap_or(desc)
}

/// `Annotations.strings`: a text, a class, or the texts and classes of an array.
pub fn strings(annotation: Option<&Annotation>, name: &str) -> Vec<String> {
    let one = |value: &Element| match value {
        Element::Text(text) => Some(text.to_string()),
        Element::Class(desc) => Some(internal_name(desc).to_string()),
        _ => None,
    };
    match value(annotation, name) {
        Some(Element::Array(items)) => items.iter().filter_map(one).collect(),
        Some(single) => one(single).into_iter().collect(),
        None => Vec::new(),
    }
}

/// `Annotations.enumValue`: the constant's name when the element is an enum constant.
pub fn enum_value<'a>(annotation: Option<&'a Annotation>, name: &str) -> Option<&'a str> {
    match value(annotation, name)? {
        Element::Enum(_, constant) => Some(constant),
        _ => None,
    }
}

/// The annotations an element holds: one nested annotation, or those of an array.
pub fn nested<'a>(annotation: Option<&'a Annotation>, name: &str) -> Vec<&'a Annotation> {
    match value(annotation, name) {
        Some(Element::Annotation(single)) => vec![single],
        Some(Element::Array(items)) => items
            .iter()
            .filter_map(|item| match item {
                Element::Annotation(inner) => Some(&**inner),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}
