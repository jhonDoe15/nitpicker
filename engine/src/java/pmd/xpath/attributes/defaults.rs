use crate::java::pmd::tree::{PNode, Value};

const TYPE_DECLARATIONS: &[&str] = &[
    "ClassDeclaration",
    "EnumDeclaration",
    "RecordDeclaration",
    "AnnotationTypeDeclaration",
];

pub fn fill(nodes: &mut [PNode]) {
    for node in nodes {
        match node.name {
            "ClassType" => {
                add(node, "PackageQualifier", text(""));
                let qualified =
                    matches!(get(node, "PackageQualifier"), Some(Value::Text(written)) if !written.is_empty());
                add(node, "FullyQualified", Value::Flag(qualified));
            }
            "VariableId" => add(node, "EnumConstant", Value::Flag(false)),
            "BreakStatement" | "ContinueStatement" => add(node, "Label", text("")),
            "ImportDeclaration" => add(node, "ImportedSimpleName", text("")),
            "SuperExpression" => add(node, "ParenthesisDepth", Value::Whole(0)),
            name if TYPE_DECLARATIONS.contains(&name) => add(node, "CanonicalName", text("")),
            _ => {}
        }
    }
}

fn text(written: &str) -> Value {
    Value::Text(written.into())
}

fn get<'n>(node: &'n PNode, key: &str) -> Option<&'n Value> {
    node.attributes
        .iter()
        .find(|(known, _)| *known == key)
        .map(|(_, value)| value)
}

fn add(node: &mut PNode, key: &'static str, value: Value) {
    if get(node, key).is_none() {
        node.attributes.push((key, value));
    }
}
