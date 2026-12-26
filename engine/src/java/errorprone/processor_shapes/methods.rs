//! The methods and constructors of a class file against those of the source.
use super::super::processor_audit::{body_members, parameter_nodes};
use super::super::processor_values::{
    annotation_nodes, parameter_difference, throws_differ, type_surplus, value_difference,
};
use super::access::{
    ACC_BRIDGE, ACC_FINAL, ACC_PUBLIC, ACC_SYNTHETIC, ACC_VARARGS, METHOD_ACCESS, VISIBILITY,
    implicit_public_constructor, method_access,
};
use super::annotations::{dropped, header_annotations, unkept};
use super::{Shapes, same_type};
use crate::engine::source::SourceFile;
use crate::java::types::classfile::descriptor_method;
use crate::java::types::compiled::{ACC_STATIC, CompiledMethod};
use crate::java::types::model::{Method, Type};
use tree_sitter::Node;

/// A member javac writes into a record when the source declares no member of that signature: `equals(Object)`,
/// `hashCode()` and `toString()`. An overload of the same name and count is no reason for it to leave one out.
fn added_by_javac(kind: &str, name: &str, descriptor: &str) -> bool {
    kind == "record_declaration"
        && matches!(
            (name, descriptor),
            ("equals", "(Ljava/lang/Object;)Z") | ("hashCode", "()I") | ("toString", "()Ljava/lang/String;")
        )
}

/// The methods or constructors of the class body with this name and parameter count, in source order.
fn method_nodes<'t>(declaration: Node<'t>, file: &SourceFile, name: &str, count: usize) -> Vec<Node<'t>> {
    body_members(declaration)
        .into_iter()
        .filter(|member| match member.kind() {
            "constructor_declaration" => name == "<init>",
            "method_declaration" | "annotation_type_element_declaration" => member
                .child_by_field_name("name")
                .is_some_and(|found| file.text_of(found) == name),
            _ => false,
        })
        .filter(|member| parameter_nodes(file, *member).len() == count)
        .collect()
}

/// A method of the class file with the one of the source it was compiled from.
struct Pair<'a, 't> {
    source: &'a Method,
    method: &'a CompiledMethod,
    is_constructor: bool,
    /// A record's canonical constructor or accessor, which takes its annotations from the components.
    is_implied: bool,
    /// The syntax node of the source method, when the index and the tree list the same overloads.
    node: Option<Node<'t>>,
}

impl<'a, 't> Shapes<'a, 't> {
    pub fn methods(&self) -> Option<String> {
        self.class
            .methods
            .iter()
            .filter(|method| {
                method.access & (ACC_SYNTHETIC | ACC_BRIDGE) == 0 && method.name != "<clinit>" && !method.generated
            })
            .find_map(|method| self.method(method))
    }

    fn method(&self, method: &'a CompiledMethod) -> Option<String> {
        let kind = self.declaration.kind();
        let has_constructor =
            !self.local && matches!(kind, "class_declaration" | "enum_declaration" | "record_declaration");
        if method.name == "<init>" && !has_constructor {
            return None;
        }
        let Some((mut parameters, returns)) = descriptor_method(&method.descriptor) else {
            return Some(format!("method {} descriptor", method.name));
        };
        parameters.drain(..self.hidden_parameters(method).min(parameters.len()));
        let candidates: Vec<&Method> = self
            .info
            .methods
            .iter()
            .filter(|source| source.name == method.name && source.parameters.len() == parameters.len())
            .collect();
        if candidates.is_empty() && method.name != "<init>" {
            return None;
        }
        let shown = format!("method {}{}", method.name, method.descriptor);
        let Some(pair) = self.pair(method, &candidates, &parameters, &returns) else {
            let is_added = added_by_javac(kind, &method.name, &method.descriptor);
            return (!is_added).then_some(shown);
        };
        self.method_access(&pair)
            .or_else(|| self.method_header(&pair))
            .or_else(|| self.method_declaration(&pair))
            .map(|what| format!("{shown} {what}"))
    }

    /// The parameters javac adds in front: an enum constant's name and position, an inner class's outer object.
    fn hidden_parameters(&self, method: &CompiledMethod) -> usize {
        match self.declaration.kind() {
            _ if method.name != "<init>" => 0,
            "enum_declaration" => 2,
            "class_declaration" => usize::from(self.class.nested.is_some_and(|access| access & ACC_STATIC == 0)),
            _ => 0,
        }
    }

    fn pair(
        &self,
        method: &'a CompiledMethod,
        candidates: &[&'a Method],
        parameters: &[Type],
        returns: &Type,
    ) -> Option<Pair<'a, 't>> {
        let is_constructor = method.name == "<init>";
        let at = candidates.iter().position(|source| {
            let mut pairs = source.parameters.iter().zip(parameters);
            pairs.all(|(written, found)| same_type(written, found))
                && (is_constructor || same_type(&source.returns, returns))
        })?;
        let nodes = method_nodes(self.declaration, self.file, &method.name, parameters.len());
        Some(Pair {
            source: candidates[at],
            method,
            is_constructor,
            is_implied: is_constructor && self.components.len() == parameters.len()
                || parameters.is_empty() && self.components.contains(&method.name),
            node: nodes.get(at).copied().filter(|_| nodes.len() == candidates.len()),
        })
    }

    fn method_access(&self, pair: &Pair) -> Option<String> {
        let checked = match pair.is_constructor {
            true => VISIBILITY,
            false if self.follows => METHOD_ACCESS & !(ACC_STATIC | ACC_FINAL),
            false => METHOD_ACCESS,
        };
        let mask = ACC_VARARGS | checked;
        let mut expected = method_access(pair.source, self.declaration.kind(), pair.is_constructor);
        if pair.source.varargs {
            expected |= ACC_VARARGS;
        }
        if pair.is_constructor && expected & VISIBILITY == 0 && implicit_public_constructor(self.declaration) {
            expected |= ACC_PUBLIC;
        }
        (pair.method.access & mask != expected & mask).then(|| "access".to_string())
    }

    /// The annotations and exceptions of the method, as the index has them.
    fn method_header(&self, pair: &Pair) -> Option<String> {
        if pair.is_implied {
            return None;
        }
        let (source, method) = (pair.source, pair.method);
        let mut written = source.detail.annotations.clone();
        written.extend(header_annotations(self.file, self.declaration, &method.name));
        if let Some(extra) = unkept(&written, &method.annotations, self.index) {
            return Some(format!("annotation {extra}"));
        }
        let target = if pair.is_constructor { "CONSTRUCTOR" } else { "METHOD" };
        let kept = [method.annotations.clone(), method.type_annotations.clone()].concat();
        if let Some(gone) = dropped(&written, &kept, self.index, target) {
            return Some(format!("annotation {gone} dropped"));
        }
        throws_differ(&source.throws, &method.exceptions).then(|| "throws".to_string())
    }

    /// The values of the annotations, those of the parameters and the type annotations, from the syntax tree.
    fn method_declaration(&self, pair: &Pair) -> Option<String> {
        let node = pair.node.filter(|_| !pair.is_implied)?;
        let (file, method) = (self.file, pair.method);
        let written = &pair.source.detail.parameter_annotations;
        let dropped_here = |written: &[String], kept: &[String]| dropped(written, kept, self.index, "PARAMETER");
        value_difference(file, &annotation_nodes(node), &method.annotation_values)
            .or_else(|| parameter_difference(file, node, method, written, dropped_here))
            .or_else(|| {
                let body: Vec<Node> = node.child_by_field_name("body").into_iter().collect();
                type_surplus(file, node, &body, &method.type_annotations)
                    .map(|extra| format!("type annotation {extra}"))
            })
    }
}
