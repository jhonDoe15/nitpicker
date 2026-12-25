//! Reading the arguments of an annotation as Error Prone's matchers do: `value` is the implicit name of a lone argument.
use crate::java::helpers::arguments;
use tree_sitter::Node;

/// The expression given for the argument called `name`: a bare lone value counts as `value`.
pub fn annotation_value<'t>(source: &str, annotation: Node<'t>, name: &str) -> Option<Node<'t>> {
    let arguments = arguments(annotation);
    for argument in &arguments {
        if argument.kind() == "element_value_pair" {
            let key = argument.child_by_field_name("key")?;
            if &source[key.start_byte()..key.end_byte()] == name {
                return argument.child_by_field_name("value");
            }
        } else if name == "value" && arguments.len() == 1 {
            return Some(*argument);
        }
    }
    None
}
