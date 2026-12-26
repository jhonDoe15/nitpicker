//! The part of the class-file audit that looks past names and counts: a class's superclass, interfaces and access,
//! each member's erased types, its access bits, `transient`, `throws` clause and constant value, and the annotations
//! javac kept on it (added ones; dropped ones when the index knows the annotation type's retention, from a class file
//! or from its source), with their element values, on parameters and as type annotations, against what the type index
//! read from the source (`processor_values` reads the values from the syntax tree); and the class files next to a
//! file's classes that none of them accounts for. A type the index could not resolve compares by its written name.
//! Not compared: code.
use super::processor_audit::record_components;
use super::processor_values::{annotation_nodes, type_surplus, value_difference};
use crate::engine::source::{SourceFile, Up};
use crate::java::helpers::class_body;
use crate::java::types::compiled::CompiledClass;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Type};
use tree_sitter::Node;

mod access;
mod annotations;
mod fields;
mod header;
mod left_over;
mod methods;

pub use left_over::unaccounted;

/// `bridge-method-injector` marks each class it adds `@WithBridgeMethods` bridges to after the compile. The bridges
/// are synthetic, so the mark is all that shows: the class is otherwise what its source says.
const BRIDGES_ADDED: &str = "com.infradna.tool.bridge_method_injector.BridgeMethodsAdded";

/// A class of the source beside its class file.
struct Shapes<'a, 't> {
    file: &'a SourceFile,
    declaration: Node<'t>,
    info: &'a ClassInfo,
    class: &'a CompiledClass,
    index: &'a TypeIndex,
    /// Lombok or another processor changes the class, so some access bits follow the class file.
    follows: bool,
    /// A local or anonymous class.
    local: bool,
    /// The names of a record's components.
    components: Vec<String>,
}

/// The first member whose type, access or kept annotations differ from the source, as `kind name what`.
pub fn shape_difference(
    file: &SourceFile,
    declaration: Node,
    info: &ClassInfo,
    class: &CompiledClass,
    index: &TypeIndex,
    follows: bool,
) -> Option<String> {
    let components = record_components(file, declaration);
    let holder = declaration.up().map(|holder| holder.kind());
    let shapes = Shapes {
        file,
        declaration,
        info,
        class,
        index,
        follows,
        local: !matches!(
            holder,
            Some("program" | "class_body" | "interface_body" | "enum_body_declarations" | "annotation_type_body")
        ),
        components: components.into_iter().map(|(name, _)| name).collect(),
    };
    shapes
        .header()
        .or_else(|| shapes.annotations())
        .or_else(|| shapes.fields())
        .or_else(|| shapes.methods())
}

impl Shapes<'_, '_> {
    /// The annotations of the class itself.
    fn annotations(&self) -> Option<String> {
        let (class, written) = (self.class, &self.info.class_annotations);
        let kept = class.annotations.iter();
        let kept: Vec<String> = kept
            .filter(|name| name.replace('$', ".") != BRIDGES_ADDED)
            .cloned()
            .collect();
        if let Some(extra) = annotations::unkept(written, &kept, self.index) {
            return Some(format!("annotation {extra}"));
        }
        let kept = [class.annotations.clone(), class.type_annotations.clone()].concat();
        if let Some(gone) = annotations::dropped(written, &kept, self.index, "TYPE") {
            return Some(format!("annotation {gone} dropped"));
        }
        let body: Vec<Node> = class_body(self.declaration).into_iter().collect();
        value_difference(self.file, &annotation_nodes(self.declaration), &class.annotation_values).or_else(|| {
            type_surplus(self.file, self.declaration, &body, &class.type_annotations)
                .map(|extra| format!("type annotation {extra}"))
        })
    }
}

fn same_name(source: &str, compiled: &str) -> bool {
    source == "?" || source == compiled || compiled.ends_with(&format!(".{source}"))
}

/// The same erased type, or one the index could not resolve whose written name ends the class-file name.
fn same_type(source: &Type, compiled: &Type) -> bool {
    match (source, compiled) {
        (Type::Array(left), Type::Array(right)) => same_type(left, right),
        (Type::Class(name, _), Type::Class(found, _)) => {
            let found = found.replace('$', ".");
            name == "?" || *name == found || found.ends_with(&format!(".{name}"))
        }
        (Type::Class(name, _), _) => name == "?",
        _ => source.erased().name() == compiled.name(),
    }
}
