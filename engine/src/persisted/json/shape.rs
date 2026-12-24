use super::super::java::{child, children, column};
use super::model::{Converter, File, Property, Root, Type};
use super::text::{capitalized, class_named, decapitalized, explicit, quoted};
use tree_sitter::{Node, Parser};

const CUSTOM: [&str; 11] = [
    "@JsonCreator",
    "@JsonAnySetter",
    "@JsonDeserialize",
    "@JsonSerialize",
    "@JsonTypeInfo",
    "@JsonValue",
    "@JsonNaming",
    "@JsonAutoDetect",
    "@JsonFormat",
    "@JsonAppend",
    "@JsonView",
];
const HAND_MAPPED: [&str; 2] = ["addMixIn", "NamingStrategy"];
const DECLARATIONS: [&str; 4] = [
    "class_declaration",
    "record_declaration",
    "enum_declaration",
    "interface_declaration",
];

struct Source<'a> {
    text: &'a str,
}

struct Annotations<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Annotations<'a> {
    fn get(&self, name: &str) -> Option<&'a str> {
        self.0
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, arguments)| *arguments)
    }
}

impl<'a> Source<'a> {
    fn of(&self, node: Node) -> &'a str {
        &self.text[node.byte_range()]
    }

    fn annotations(&self, declaration: Node) -> Annotations<'a> {
        let parts = child(declaration, "modifiers")
            .map(children)
            .unwrap_or_default();
        Annotations(
            parts
                .into_iter()
                .filter_map(|part| {
                    let name = self.of(part.child_by_field_name("name")?);
                    let arguments = part
                        .child_by_field_name("arguments")
                        .map_or("", |arguments| self.of(arguments));
                    Some((name.rsplit('.').next().unwrap_or(name), arguments))
                })
                .collect(),
        )
    }

    fn modifier(&self, declaration: Node, keyword: &str) -> bool {
        child(declaration, "modifiers").is_some_and(|modifiers| {
            let mut cursor = modifiers.walk();
            modifiers
                .children(&mut cursor)
                .any(|part| part.kind() == keyword)
        })
    }

    fn names(&self, member: Node) -> Vec<&'a str> {
        let declarators = if member.kind() == "formal_parameter" {
            vec![member]
        } else {
            children(member)
                .into_iter()
                .filter(|part| part.kind() == "variable_declarator")
                .collect()
        };
        declarators
            .into_iter()
            .filter_map(|part| part.child_by_field_name("name"))
            .map(|name| self.of(name))
            .collect()
    }

    fn members(&self, declaration: Node<'a>) -> Vec<Node<'a>> {
        let body = declaration
            .child_by_field_name("body")
            .map(children)
            .unwrap_or_default();
        let components = declaration
            .child_by_field_name("parameters")
            .map(children)
            .unwrap_or_default();
        components
            .into_iter()
            .chain(
                body.into_iter()
                    .filter(|one| one.kind() == "field_declaration"),
            )
            .collect()
    }

    fn properties(&self, declaration: Node<'a>) -> (Vec<Property>, bool) {
        let marks = self.annotations(declaration);
        let all_read = declaration.kind() == "record_declaration"
            || ["Data", "Getter", "Value"]
                .iter()
                .any(|mark| marks.get(mark).is_some());
        let body = self.of(declaration);
        let record = declaration.kind() == "record_declaration";
        let mut unread = false;
        let mut found = Vec::new();
        for member in self.members(declaration) {
            let marks = self.annotations(member);
            let Some(kind) = member.child_by_field_name("type") else {
                continue;
            };
            if self.modifier(member, "static")
                || self.modifier(member, "transient")
                || marks.get("JsonIgnore").is_some()
            {
                continue;
            }
            for name in self.names(member) {
                let upper = capitalized(name);
                let read = all_read
                    || self.modifier(member, "public")
                    || marks.get("JsonProperty").is_some()
                    || marks.get("Getter").is_some()
                    || body.contains(&format!(" get{upper}("))
                    || body.contains(&format!(" is{upper}("));
                if !read {
                    continue;
                }
                let property = marks.get("JsonProperty").unwrap_or_default();
                if property.contains("WRITE_ONLY") {
                    continue;
                }
                let renamed = explicit(property);
                unread |= renamed == Some(None);
                let boolean = !record && self.of(kind) == "boolean";
                let implicit = name
                    .strip_prefix("is")
                    .filter(|rest| boolean && rest.starts_with(char::is_uppercase))
                    .map_or_else(|| name.to_string(), decapitalized);
                found.push(Property {
                    name: renamed.flatten().unwrap_or(implicit),
                    written: self.of(kind).to_string(),
                    aliases: marks.get("JsonAlias").map(quoted).unwrap_or_default(),
                });
            }
        }
        (found, unread)
    }

    fn roots(&self, declaration: Node<'a>, entity: &str, file: &mut File) {
        for member in self.members(declaration) {
            let marks = self.annotations(member);
            let Some(kind) = member.child_by_field_name("type") else {
                continue;
            };
            let native = marks
                .get("JdbcTypeCode")
                .is_some_and(|text| text.contains("SqlTypes.JSON"));
            if self.modifier(member, "static")
                || marks.get("Transient").is_some()
                || self.modifier(member, "transient")
            {
                continue;
            }
            for name in self.names(member) {
                file.roots.push(Root {
                    entity: entity.to_string(),
                    field: name.to_string(),
                    column: column(marks.get("Column"), name),
                    written: self.of(kind).to_string(),
                    converter: marks.get("Convert").and_then(class_named),
                    native,
                });
            }
        }
    }

    fn converter(&self, declaration: Node, name: &str) -> Option<Converter> {
        let text = self.of(declaration);
        let packed: String = text.split_whitespace().collect();
        let value = packed
            .split_once("AttributeConverter<")?
            .1
            .split_once(",String>")?
            .0;
        let written = packed
            .split_once("writeValueAsString(")?
            .1
            .split_once(')')?
            .0;
        let whole = text.contains(&format!("{value} {written}"));
        let read = packed.contains("readValue(")
            && (packed.contains(&format!("{value}.class")) || packed.contains("TypeReference"));
        if !whole || !read || HAND_MAPPED.iter().any(|mark| text.contains(mark)) {
            return None;
        }
        Some(Converter {
            name: name.to_string(),
            value: value.to_string(),
            applies: self
                .annotations(declaration)
                .get("Converter")
                .is_some_and(|arguments| arguments.contains("true")),
        })
    }

    fn types(&self, node: Node<'a>, outer: &str, file: &mut File) {
        for declaration in children(node) {
            if !DECLARATIONS.contains(&declaration.kind()) {
                continue;
            }
            let Some(name) = declaration.child_by_field_name("name") else {
                continue;
            };
            let name = format!("{outer}{}", self.of(name));
            let text = self.of(declaration);
            let marks = self.annotations(declaration);
            let implements = declaration
                .child_by_field_name("interfaces")
                .is_some_and(|list| {
                    !matches!(
                        self.of(list).trim_start_matches("implements").trim(),
                        "Serializable" | "java.io.Serializable"
                    )
                });
            let inherits = implements
                || declaration.child_by_field_name("superclass").is_some()
                || declaration.kind() == "interface_declaration";
            let (properties, unread) = self.properties(declaration);
            file.types.push(Type {
                line: declaration.start_position().row + 1,
                properties,
                enumeration: declaration.kind() == "enum_declaration",
                custom: inherits || unread || CUSTOM.iter().any(|mark| text.contains(mark)),
                ignores_unknown: marks.get("JsonIgnoreProperties").is_some_and(|arguments| {
                    arguments.contains("ignoreUnknown") && arguments.contains("true")
                }),
                text: text.to_string(),
                name: name.clone(),
            });
            if ["Entity", "Embeddable", "MappedSuperclass"]
                .iter()
                .any(|mark| marks.get(mark).is_some())
            {
                self.roots(declaration, &name, file);
            }
            file.converters.extend(self.converter(declaration, &name));
            if let Some(body) = declaration.child_by_field_name("body") {
                self.types(body, &format!("{name}."), file);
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
    let source = Source { text };
    let mut file = File {
        path: path.to_string(),
        ..File::default()
    };
    for part in children(tree.root_node()) {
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
    source.types(tree.root_node(), "", &mut file);
    Some(file)
}
