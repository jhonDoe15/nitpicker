//! `classes/Beans.java`: Spring beans by their stereotype annotations, and annotations on a method or its class.
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::class::{ClassFile, Method};
use crate::java::effects::classes::annotations::{Annotated, find_any};
use crate::java::effects::classes::index::ClassIndex;

const STEREOTYPES: &[&str] = &[
    "Lorg/springframework/stereotype/Component;",
    "Lorg/springframework/stereotype/Service;",
    "Lorg/springframework/stereotype/Repository;",
    "Lorg/springframework/stereotype/Controller;",
    "Lorg/springframework/web/bind/annotation/RestController;",
];

/// Whether the class has a stereotype, directly or through an annotation that has one.
pub fn stereotype(index: &ClassIndex, class: &ClassFile) -> bool {
    let composed = |desc: &str| {
        let kind = desc.get(1..desc.len().saturating_sub(1)).unwrap_or("");
        let header = index.header(kind);
        STEREOTYPES.iter().any(|stereotype| header.annotated(stereotype))
    };
    class
        .annotations()
        .any(|annotation| STEREOTYPES.contains(&&*annotation.desc) || composed(&annotation.desc))
}

/// `Beans.onMethodOrClass`: the first of the annotations on the method, else on its class.
pub fn on_method_or_class<'a>(owner: &'a ClassFile, method: &'a Method, descs: &[&str]) -> Option<&'a Annotation> {
    method
        .any_annotation(descs)
        .or_else(|| find_any(descs, &owner.visible_annotations, &owner.invisible_annotations))
}
