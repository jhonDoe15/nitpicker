use tree_sitter::{Node, Parser};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    Position,
    Name,
}

pub struct Enum {
    pub name: String,
    pub constants: Vec<String>,
    pub line: usize,
    pub path: String,
}

pub struct Field {
    pub type_name: String,
    pub name: String,
    pub column: String,
    pub stored: Stored,
}

pub struct Entity {
    pub name: String,
    pub extends: bool,
    pub fields: Vec<Field>,
}

#[derive(Default)]
pub struct File {
    pub path: String,
    pub package: String,
    pub imports: Vec<String>,
    pub enums: Vec<Enum>,
    pub entities: Vec<Entity>,
    pub converted: Vec<String>,
}

const SKIPPED_ENTITY: [&str; 5] = [
    "Access",
    "Convert",
    "Converts",
    "AttributeOverride",
    "AttributeOverrides",
];

const ENTITY: [&str; 3] = ["Entity", "MappedSuperclass", "Embeddable"];
const MAPPED_BY_CODE: [&str; 7] = [
    "Formula",
    "Convert",
    "Converts",
    "Type",
    "JdbcTypeCode",
    "JdbcType",
    "Transient",
];
const ON_A_GETTER: [&str; 4] = ["Id", "EmbeddedId", "Column", "Enumerated"];

pub fn relevant(text: &str) -> bool {
    text.contains("enum ")
        || ENTITY.iter().any(|mark| text.contains(&format!("@{mark}")))
        || text.contains("@Converter")
}

pub(super) fn column(arguments: Option<&str>, name: &str) -> String {
    arguments
        .and_then(|arguments| {
            let after = arguments.split_once("name")?.1;
            let quoted = after.trim_start().strip_prefix('=')?.trim_start();
            let written = quoted.strip_prefix('"')?.split_once('"')?.0;
            Some(written.trim_matches(['`', '\\', '[', ']']).to_string())
        })
        .unwrap_or_else(|| name.to_string())
}

pub(super) fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

pub(super) fn child<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    children(node).into_iter().find(|part| part.kind() == kind)
}

struct Source<'a> {
    text: &'a str,
    path: &'a str,
    persistence: bool,
}

struct Annotation<'a> {
    name: &'a str,
    arguments: &'a str,
}

impl<'a> Source<'a> {
    fn of(&self, node: Node) -> &'a str {
        &self.text[node.byte_range()]
    }

    fn annotations(&self, declaration: Node) -> Vec<Annotation<'a>> {
        let Some(modifiers) = child(declaration, "modifiers") else {
            return Vec::new();
        };
        children(modifiers)
            .into_iter()
            .filter_map(|part| {
                let name = self.of(part.child_by_field_name("name")?);
                Some(Annotation {
                    name: name.rsplit('.').next().unwrap_or(name),
                    arguments: part
                        .child_by_field_name("arguments")
                        .map_or("", |arguments| self.of(arguments)),
                })
            })
            .collect()
    }

    fn modifier(&self, declaration: Node, keyword: &str) -> bool {
        child(declaration, "modifiers").is_some_and(|modifiers| {
            let mut cursor = modifiers.walk();
            modifiers
                .children(&mut cursor)
                .any(|part| part.kind() == keyword)
        })
    }

    fn field(&self, declaration: Node) -> Vec<Field> {
        let annotations = self.annotations(declaration);
        let skipped = self.modifier(declaration, "static")
            || self.modifier(declaration, "transient")
            || annotations
                .iter()
                .any(|annotation| MAPPED_BY_CODE.contains(&annotation.name));
        let Some(kind) = declaration.child_by_field_name("type") else {
            return Vec::new();
        };
        if skipped || !matches!(kind.kind(), "type_identifier" | "scoped_type_identifier") {
            return Vec::new();
        }
        let stored = annotations
            .iter()
            .find(|annotation| annotation.name == "Enumerated")
            .filter(|annotation| annotation.arguments.contains("STRING"))
            .map_or(Stored::Position, |_| Stored::Name);
        let named = if declaration.kind() == "formal_parameter" {
            vec![declaration]
        } else {
            children(declaration)
                .into_iter()
                .filter(|part| part.kind() == "variable_declarator")
                .collect()
        };
        named
            .into_iter()
            .filter_map(|part| {
                let name = self.of(part.child_by_field_name("name")?);
                Some(Field {
                    type_name: self.of(kind).to_string(),
                    name: name.to_string(),
                    column: column(
                        annotations
                            .iter()
                            .find(|annotation| annotation.name == "Column")
                            .map(|annotation| annotation.arguments),
                        name,
                    ),
                    stored,
                })
            })
            .collect()
    }

    fn entity(&self, declaration: Node, name: &str) -> Option<Entity> {
        let annotations = self.annotations(declaration);
        let marked = annotations
            .iter()
            .any(|annotation| ENTITY.contains(&annotation.name));
        if !marked || !self.persistence {
            return None;
        }
        if annotations
            .iter()
            .any(|annotation| SKIPPED_ENTITY.contains(&annotation.name))
        {
            return None;
        }
        let body = declaration.child_by_field_name("body")?;
        let by_getter = children(body).into_iter().any(|member| {
            member.kind() == "method_declaration"
                && self
                    .annotations(member)
                    .iter()
                    .any(|annotation| ON_A_GETTER.contains(&annotation.name))
        });
        if by_getter {
            return None;
        }
        let components = declaration
            .child_by_field_name("parameters")
            .map(children)
            .unwrap_or_default();
        Some(Entity {
            name: name.to_string(),
            extends: declaration.child_by_field_name("superclass").is_some(),
            fields: children(body)
                .into_iter()
                .filter(|member| member.kind() == "field_declaration")
                .chain(components)
                .flat_map(|member| self.field(member))
                .collect(),
        })
    }

    fn converted(&self, declaration: Node) -> Vec<String> {
        let applies = self.annotations(declaration).iter().any(|annotation| {
            annotation.name == "Converter" && annotation.arguments.contains("true")
        });
        if !applies {
            return Vec::new();
        }
        self.of(declaration)
            .split(|letter: char| !(letter.is_alphanumeric() || letter == '_' || letter == '.'))
            .filter(|word| word.starts_with(|letter: char| letter.is_alphabetic()))
            .map(str::to_string)
            .collect()
    }

    fn types(&self, node: Node, outer: &str, file: &mut File) {
        for declaration in children(node) {
            let Some(name) = declaration.child_by_field_name("name") else {
                continue;
            };
            let name = format!("{outer}{}", self.of(name));
            match declaration.kind() {
                "enum_declaration" => {
                    if self.of(declaration).contains("@EnumeratedValue") {
                        continue;
                    }
                    let body = declaration.child_by_field_name("body");
                    let constants = body.map(children).unwrap_or_default();
                    file.enums.push(Enum {
                        constants: constants
                            .into_iter()
                            .filter(|part| part.kind() == "enum_constant")
                            .filter_map(|part| part.child_by_field_name("name"))
                            .map(|part| self.of(part).to_string())
                            .collect(),
                        line: declaration.start_position().row + 1,
                        path: self.path.to_string(),
                        name: name.clone(),
                    });
                }
                "class_declaration" | "record_declaration" | "interface_declaration" => {
                    file.entities.extend(self.entity(declaration, &name));
                    file.converted.extend(self.converted(declaration));
                    if let Some(body) = declaration.child_by_field_name("body") {
                        self.types(body, &format!("{name}."), file);
                    }
                }
                _ => {}
            }
        }
    }
}

pub fn read(path: &str, text: &str) -> Option<File> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(text, None)?;
    let root = tree.root_node();
    let source = Source {
        text,
        path,
        persistence: text.contains("jakarta.persistence") || text.contains("javax.persistence"),
    };
    let mut file = File {
        path: path.to_string(),
        ..File::default()
    };
    for part in children(root) {
        let words = source
            .of(part)
            .trim_end_matches(';')
            .split_whitespace()
            .last()
            .unwrap_or_default();
        match part.kind() {
            "package_declaration" => file.package = words.to_string(),
            "import_declaration" => file.imports.push(words.to_string()),
            _ => {}
        }
    }
    source.types(root, "", &mut file);
    Some(file)
}
