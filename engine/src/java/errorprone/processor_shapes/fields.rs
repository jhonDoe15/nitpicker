//! The fields of a class file against those of the source.
use super::super::processor_audit::body_members;
use super::super::processor_values::{annotation_nodes, constant_difference, type_surplus, value_difference};
use super::access::{ACC_SYNTHETIC, ACC_TRANSIENT, FIELD_ACCESS, field_access};
use super::annotations::{constant_annotations, dropped, unkept};
use super::{Shapes, same_type};
use crate::engine::source::SourceFile;
use crate::java::helpers::has_modifier;
use crate::java::types::classfile::descriptor_type;
use crate::java::types::compiled::CompiledField;
use crate::java::types::model::{Field, flag};
use tree_sitter::Node;

/// The declaration and the declarator of a field of the class body, by name.
fn field_node<'t>(declaration: Node<'t>, file: &SourceFile, name: &str) -> Option<(Node<'t>, Node<'t>)> {
    for member in body_members(declaration)
        .into_iter()
        .filter(|member| matches!(member.kind(), "field_declaration" | "constant_declaration"))
    {
        let mut cursor = member.walk();
        let found = member
            .children_by_field_name("declarator", &mut cursor)
            .find(|declarator| {
                declarator
                    .child_by_field_name("name")
                    .is_some_and(|found| file.text_of(found) == name)
            });
        if let Some(declarator) = found {
            return Some((member, declarator));
        }
    }
    None
}

impl Shapes<'_, '_> {
    pub fn fields(&self) -> Option<String> {
        self.class
            .fields
            .iter()
            .filter(|field| field.access & ACC_SYNTHETIC == 0 && !field.generated)
            .find_map(|field| {
                let source = self.info.fields.iter().find(|source| source.name == field.name)?;
                let what = self
                    .field_type(source, field)
                    .or_else(|| self.field_annotations(source, field))
                    .or_else(|| self.field_declaration(field))?;
                Some(format!("field {} {what}", field.name))
            })
    }

    fn field_type(&self, source: &Field, field: &CompiledField) -> Option<String> {
        let Some(kind) = descriptor_type(&field.descriptor) else {
            return Some("descriptor".to_string());
        };
        if !same_type(&source.kind, &kind) {
            return Some(format!("type {}", kind.name()));
        }
        let is_same = self.follows || field.access & FIELD_ACCESS == field_access(source);
        (!is_same).then(|| "access".to_string())
    }

    fn field_annotations(&self, source: &Field, field: &CompiledField) -> Option<String> {
        // A record's component gives its annotations to the field.
        if self.components.contains(&field.name) {
            return None;
        }
        let written = if source.flags & flag::ENUM != 0 {
            &constant_annotations(self.file, self.declaration, &field.name)
        } else {
            &source.annotations
        };
        if let Some(extra) = unkept(written, &field.annotations, self.index) {
            return Some(format!("annotation {extra}"));
        }
        let kept = [field.annotations.clone(), field.type_annotations.clone()].concat();
        dropped(written, &kept, self.index, "FIELD").map(|gone| format!("annotation {gone} dropped"))
    }

    /// What only the syntax tree tells: `transient`, the constant value and the values of the annotations.
    fn field_declaration(&self, field: &CompiledField) -> Option<String> {
        let (holder, declarator) = field_node(self.declaration, self.file, &field.name)?;
        if has_modifier(holder, "transient") != (field.access & ACC_TRANSIENT != 0) {
            return Some("transient".to_string());
        }
        let in_interface = matches!(
            self.declaration.kind(),
            "interface_declaration" | "annotation_type_declaration"
        );
        let (descriptor, value) = (&field.descriptor, field.value.as_ref());
        if constant_difference(self.file, holder, declarator, descriptor, value, in_interface) {
            return Some("constant".to_string());
        }
        value_difference(self.file, &annotation_nodes(holder), &field.annotation_values).or_else(|| {
            let initial: Vec<Node> = declarator.child_by_field_name("value").into_iter().collect();
            type_surplus(self.file, holder, &initial, &field.type_annotations)
                .map(|extra| format!("type annotation {extra}"))
        })
    }
}
