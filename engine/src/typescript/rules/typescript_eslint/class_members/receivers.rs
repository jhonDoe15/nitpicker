//! Whether an expression certainly holds something other than an object of the class around it. TypeScript lets a class
//! read a private member of any object of its own type, so a name read from anything else may be the member.
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const WRAPPERS: [&str; 3] = ["TSNonNullExpression", "ChainExpression", "TSSatisfiesExpression"];
const VALUES: [&str; 7] = [
    "Literal",
    "TemplateLiteral",
    "ArrayExpression",
    "ObjectExpression",
    "ArrowFunctionExpression",
    "FunctionExpression",
    "BinaryExpression",
];
const OPEN_TYPES: [&str; 5] = [
    "TSAnyKeyword",
    "TSUnknownKeyword",
    "TSObjectKeyword",
    "TSThisType",
    "TSConditionalType",
];
const LINKS: usize = 16;

pub struct Receivers<'r, 'a, 'v> {
    pub names: &'r Scopes<'a, 'v>,
}

/// The type written after a name: `: Type`.
pub fn annotation_of<'v>(name: Node<'v>) -> Option<Node<'v>> {
    name.node("typeAnnotation")?.node("typeAnnotation")
}

/// The declared type of a field or parameter property of the class around `node`.
fn field_type<'v>(node: Node<'v>, field: &str) -> Option<Node<'v>> {
    let body = node.ancestors().find(|ancestor| ancestor.is("ClassBody"))?;
    let named = |name: Option<Node<'v>>| name.filter(|name| name.name().as_deref() == Some(field));
    body.nodes("body").into_iter().find_map(|member| {
        if member.is("PropertyDefinition") {
            return named(member.node("key")).and_then(|_| annotation_of(member));
        }
        let parameters = member
            .node("value")
            .filter(|_| member.text("kind").as_deref() == Some("constructor"))?
            .nodes("params");
        parameters
            .into_iter()
            .filter(|parameter| parameter.is("TSParameterProperty"))
            .find_map(|parameter| {
                let inner = parameter.node("parameter")?;
                named(if inner.is("AssignmentPattern") {
                    inner.node("left")
                } else {
                    Some(inner)
                })
                .and_then(annotation_of)
            })
    })
}

impl<'v> Receivers<'_, '_, 'v> {
    /// `classes` are the names of the classes around the expression.
    pub fn is_other(&self, expression: Node<'v>, classes: &[&str]) -> bool {
        let mut at = expression;
        for _ in 0..LINKS {
            at = match at.kind() {
                kind if WRAPPERS.contains(&kind) => match at.node("expression") {
                    Some(inner) => inner,
                    None => return false,
                },
                "TSAsExpression" | "TSTypeAssertion" => {
                    return at
                        .node("typeAnnotation")
                        .is_some_and(|kind| self.is_other_type(kind, classes, 0));
                }
                "NewExpression" => {
                    return at
                        .node("callee")
                        .is_some_and(|class| class.is("Identifier") && self.is_other_name(class, classes, 0));
                }
                "MemberExpression" => {
                    let field = at
                        .node("property")
                        .filter(|_| at.node("object").is_some_and(|object| object.is("ThisExpression")));
                    let declared = field.and_then(|field| field_type(at, &field.name()?));
                    return declared.is_some_and(|kind| self.is_other_type(kind, classes, 0));
                }
                "Identifier" => {
                    if classes.contains(&&*at.name().unwrap_or_default()) {
                        return false;
                    }
                    let Some(variable) = self.names.variable_named(at) else {
                        return true;
                    };
                    let Some(first) = self.names.defs(variable).into_iter().next() else {
                        return true;
                    };
                    if first.kind == DefKind::ImportBinding || first.kind == DefKind::FunctionName {
                        return true;
                    }
                    if let Some(kind) = annotation_of(first.name) {
                        return self.is_other_type(kind, classes, 0);
                    }
                    if first.kind == DefKind::ClassName {
                        return first.node.node("superClass").is_none();
                    }
                    let plain = first.node.is("VariableDeclarator") && first.node.node("id") == Some(first.name);
                    match first.node.node("init").filter(|_| plain) {
                        Some(value) => value,
                        None => return false,
                    }
                }
                kind => return VALUES.contains(&kind),
            };
        }
        false
    }

    /// A pattern takes names from the value on its other side, or from a parameter of the type it is given.
    pub fn is_other_source(&self, pattern: Node<'v>, classes: &[&str]) -> bool {
        let inside = |node: &Node<'v>| {
            matches!(
                node.kind(),
                "Property" | "ObjectPattern" | "ArrayPattern" | "RestElement"
            )
        };
        let mut outer = pattern;
        while let Some(parent) = outer.parent().filter(inside) {
            outer = parent;
        }
        if let Some(kind) = annotation_of(outer) {
            return self.is_other_type(kind, classes, 0);
        }
        let source = outer.parent().and_then(|parent| match parent.kind() {
            "VariableDeclarator" => parent.node("init"),
            "AssignmentExpression" | "AssignmentPattern" => parent.node("right"),
            _ => None,
        });
        source.is_some_and(|source| self.is_other(source, classes))
    }

    fn is_other_name(&self, name: Node<'v>, classes: &[&str], depth: usize) -> bool {
        let Some(text) = name.name() else { return false };
        if classes.contains(&&*text) || depth > LINKS {
            return false;
        }
        let Some(declared) = self.names.variable_by_name(&text, name.start()) else {
            return true;
        };
        self.names
            .defs(declared)
            .iter()
            .all(|definition| match definition.node.kind() {
                "TSTypeParameter" => definition
                    .node
                    .node("constraint")
                    .is_some_and(|bound| self.is_other_type(bound, classes, depth + 1)),
                "TSTypeAliasDeclaration" => definition
                    .node
                    .node("typeAnnotation")
                    .is_some_and(|kind| self.is_other_type(kind, classes, depth + 1)),
                "ClassDeclaration" | "ClassExpression" => definition.node.node("superClass").is_none(),
                _ => true,
            })
    }

    fn is_other_type(&self, kind: Node<'v>, classes: &[&str], depth: usize) -> bool {
        if depth > LINKS {
            return false;
        }
        match kind.kind() {
            "TSUnionType" | "TSIntersectionType" => kind
                .nodes("types")
                .into_iter()
                .all(|part| self.is_other_type(part, classes, depth + 1)),
            "TSTypeReference" => match kind.node("typeName") {
                Some(name) if name.is("Identifier") => self.is_other_name(name, classes, depth + 1),
                _ => true,
            },
            "TSTypeQuery" => kind
                .node("exprName")
                .is_some_and(|name| name.is("Identifier") && !classes.contains(&&*name.name().unwrap_or_default())),
            name => !OPEN_TYPES.contains(&name),
        }
    }
}
