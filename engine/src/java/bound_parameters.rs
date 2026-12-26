use super::helpers::annotation_names;
use crate::engine::source::{SourceFile, Up, children};
use crate::java::visibility::imports;
use tree_sitter::Node;

const BINDINGS: &[(&str, &[&str])] = &[
    (
        "org.springframework.web.bind.annotation",
        &[
            "RequestParam",
            "RequestPart",
            "PathVariable",
            "RequestBody",
            "RequestHeader",
            "CookieValue",
            "MatrixVariable",
            "ModelAttribute",
        ],
    ),
    (
        "org.springframework.graphql.data.method.annotation",
        &["Argument", "Arguments", "ContextValue", "LocalContextValue"],
    ),
    ("org.springframework.data.repository.query", &["Param"]),
    ("com.netflix.graphql.dgs", &["InputArgument"]),
    (
        "jakarta.ws.rs",
        &[
            "PathParam",
            "QueryParam",
            "HeaderParam",
            "FormParam",
            "CookieParam",
            "BeanParam",
        ],
    ),
    (
        "javax.ws.rs",
        &[
            "PathParam",
            "QueryParam",
            "HeaderParam",
            "FormParam",
            "CookieParam",
            "BeanParam",
        ],
    ),
    ("feign", &["Param", "HeaderMap", "QueryMap"]),
    ("org.apache.ibatis.annotations", &["Param"]),
    (
        "retrofit2.http",
        &[
            "Body",
            "Field",
            "FieldMap",
            "Header",
            "HeaderMap",
            "Part",
            "PartMap",
            "Path",
            "Query",
            "QueryMap",
            "QueryName",
            "Tag",
            "Url",
        ],
    ),
];

pub fn all_bound(file: &SourceFile, parameters: &[Node]) -> bool {
    if parameters.is_empty() {
        return false;
    }
    let imports = imports(file);
    parameters.iter().all(|parameter| {
        annotation_names(file, *parameter)
            .iter()
            .any(|written| is_binding(written, &imports))
    })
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

const REPOSITORIES: &[&str] = &["Repository", "Repo", "Dao", "DAO"];
const SUBJECTS: &[&str] = &[
    "find", "read", "get", "query", "search", "stream", "count", "exists", "delete", "remove",
];

/// Whether the method of an interface that extends a repository spells its query in its name, as `findByNameAndAge`
/// does: Spring Data takes one argument for each property the name lists.
pub fn derived_query(file: &SourceFile, method: Node) -> bool {
    let Some(name) = method.child_by_field_name("name").map(|name| file.text_of(name)) else {
        return false;
    };
    let owner = method
        .up()
        .and_then(|body| body.up())
        .filter(|owner| owner.kind() == "interface_declaration");
    method.child_by_field_name("body").is_none()
        && lists_properties(name)
        && owner.is_some_and(|owner| extends_repository(file, owner))
        && !annotation_names(file, method)
            .iter()
            .any(|written| matches!(written.rsplit('.').next(), Some("Query" | "NativeQuery")))
}

fn lists_properties(name: &str) -> bool {
    let capital = |text: &str| text.starts_with(|first: char| first.is_ascii_uppercase());
    SUBJECTS
        .iter()
        .filter_map(|subject| name.strip_prefix(subject))
        .any(|rest| {
            rest.starts_with(|first: char| first.is_ascii_uppercase() || first.is_ascii_digit())
                && rest.match_indices("By").any(|(at, by)| capital(&rest[at + by.len()..]))
        })
}

fn extends_repository(file: &SourceFile, owner: Node) -> bool {
    children(owner)
        .into_iter()
        .filter(|part| part.kind() == "extends_interfaces")
        .flat_map(|part| children(part))
        .filter(|part| part.kind() == "type_list")
        .flat_map(|list| children(list))
        .any(|kind| {
            let erased = if kind.kind() == "generic_type" {
                kind.child(0).unwrap_or(kind)
            } else {
                kind
            };
            REPOSITORIES.iter().any(|end| file.text_of(erased).ends_with(end))
        })
}
