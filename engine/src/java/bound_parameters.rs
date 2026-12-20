use super::helpers::annotation_names;
use crate::engine::source::{SourceFile, children};
use tree_sitter::Node;

const BINDINGS: &[(&str, &[&str])] = &[
    (
        "org.springframework.web.bind.annotation",
        &[
            "RequestParam", "RequestPart", "PathVariable", "RequestBody", "RequestHeader", "CookieValue",
            "MatrixVariable", "ModelAttribute",
        ],
    ),
    (
        "org.springframework.graphql.data.method.annotation",
        &["Argument", "Arguments", "ContextValue", "LocalContextValue"],
    ),
    ("com.netflix.graphql.dgs", &["InputArgument"]),
    ("jakarta.ws.rs", &["PathParam", "QueryParam", "HeaderParam", "FormParam", "CookieParam", "BeanParam"]),
    ("javax.ws.rs", &["PathParam", "QueryParam", "HeaderParam", "FormParam", "CookieParam", "BeanParam"]),
];

pub fn all_bound(file: &SourceFile, parameters: &[Node]) -> bool {
    if parameters.is_empty() {
        return false;
    }
    let imports = imports(file);
    parameters.iter().all(|parameter| {
        annotation_names(file, *parameter).iter().any(|written| is_binding(written, &imports))
    })
}

fn imports(file: &SourceFile) -> Vec<String> {
    children(file.tree.root_node())
        .into_iter()
        .filter(|node| node.kind() == "import_declaration")
        .map(|node| {
            let star = children(node).iter().any(|child| child.kind() == "asterisk");
            let name = children(node)
                .into_iter()
                .find(|child| matches!(child.kind(), "scoped_identifier" | "identifier"))
                .map(|child| file.text_of(child).to_string())
                .unwrap_or_default();
            if star { format!("{name}.*") } else { name }
        })
        .collect()
}

fn is_binding(written: &str, imports: &[String]) -> bool {
    BINDINGS.iter().any(|(package, names)| {
        names.iter().any(|name| {
            let qualified = format!("{package}.{name}");
            written == qualified
                || (!written.contains('.')
                    && written == *name
                    && (imports.contains(&qualified) || imports.contains(&format!("{package}.*"))))
        })
    })
}
