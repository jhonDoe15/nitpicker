//! The type of a switch expression from the values of its branches.
use crate::engine::source::parent;
use crate::java::types::expr::select::unboxed;
use crate::java::types::expr::{switch_values, unwrap, widens};
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

/// The primitive types, one before those it converts to.
const PRIMITIVES: &[&str] = &["boolean", "byte", "short", "char", "int", "long", "float", "double"];

/// The type of results that all are primitive or have a primitive inside: their common type, or the first primitive
/// they all convert to.
fn primitive(results: &[Option<Type>]) -> Option<Type> {
    let first = results.first()?.as_ref()?;
    let inner = results.iter().map(|result| unboxed(result.as_ref()?));
    let inner = inner.collect::<Option<Vec<&str>>>()?;
    if results.iter().flatten().all(|result| result == first) {
        return Some(first.clone());
    }
    let is_common = |wide: &&&str| inner.iter().all(|name| name == *wide || widens(name, wide));
    PRIMITIVES.iter().find(is_common).map(|name| Type::Primitive(name))
}

impl Resolver<'_> {
    /// The type of a switch expression that does not take it from where it stands: one that initialises a `var` with
    /// results of one class type (or `null`), or that has only primitive results there or as an argument.
    pub(super) fn switch_result(&self, expression: Node) -> Option<Type> {
        let mut holder = parent(expression)?;
        while holder.kind() == "parenthesized_expression" {
            holder = parent(holder)?;
        }
        if holder.kind() == "argument_list" {
            return primitive(&self.switch_results(expression));
        }
        let declarator = Some(holder).filter(|holder| holder.kind() == "variable_declarator")?;
        let written = parent(declarator)?.child_by_field_name("type")?;
        (self.file.text_of(written) == "var")
            .then(|| self.common_result(expression))
            .flatten()
    }

    fn switch_results(&self, expression: Node) -> Vec<Option<Type>> {
        let values = switch_values(expression).into_iter();
        let result = |value: Node| {
            let inner = unwrap(value);
            if inner.kind() == "switch_expression" {
                self.common_result(inner)
            } else {
                self.type_of(value)
            }
        };
        values.map(result).collect()
    }

    /// The type the results of a switch expression have in common, where nothing wants another one.
    pub fn common_result(&self, expression: Node) -> Option<Type> {
        let results = self.switch_results(expression);
        if let Some(found) = primitive(&results) {
            return Some(found);
        }
        let mut classes = results.iter().filter(|result| !matches!(result, Some(Type::Null)));
        let first = classes.next()?.clone()?;
        (matches!(first, Type::Class(..)) && classes.all(|result| result.as_ref() == Some(&first))).then_some(first)
    }
}
