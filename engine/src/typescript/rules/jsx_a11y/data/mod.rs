//! The ARIA tables of aria-query 5.3.2 and axobject-query 4.1.0 (both Apache-2.0) that the plugin reads, written
//! by `parity/jsx-a11y-tables.mts` into `tables.jsonl`, each in its package's own order.
use serde_json::Value as Json;
use std::collections::HashMap;
use std::sync::OnceLock;

/// An element and the attributes (name, and the value when one is required) that make it match.
pub struct Schema {
    pub name: String,
    pub attributes: Vec<(String, Option<String>)>,
}

/// An ARIA property or state: its value type, and its allowed tokens.
pub struct Property {
    pub name: String,
    pub kind: String,
    pub values: Vec<Json>,
}

pub struct Role {
    pub name: String,
    pub is_abstract: bool,
    /// Whether some chain of its super classes passes through `widget`.
    pub widget: bool,
    pub required: Vec<String>,
    pub props: Vec<String>,
}

#[derive(Default)]
pub struct Tables {
    /// The DOM elements, with whether the element is reserved (takes no ARIA).
    pub dom: HashMap<String, bool>,
    pub aria: Vec<Property>,
    pub roles: Vec<Role>,
    pub element_roles: Vec<(Schema, Vec<String>)>,
    pub element_objects: Vec<(Schema, Vec<String>)>,
    pub object_types: HashMap<String, String>,
    pub object_roles: HashMap<String, Vec<String>>,
    /// For each role, the elements that have it natively; `None` attributes when the schema gives none.
    pub role_elements: HashMap<String, Vec<(String, Option<Vec<(String, Option<String>)>>)>>,
}

impl Tables {
    pub fn role(&self, name: &str) -> Option<&Role> {
        self.roles.iter().find(|role| role.name == name)
    }

    pub fn property(&self, name: &str) -> Option<&Property> {
        self.aria.iter().find(|property| property.name == name)
    }
}

fn strings(value: &Json) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn text(value: &Json) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn attributes(value: &Json) -> Vec<(String, Option<String>)> {
    let pairs = value.as_array().cloned().unwrap_or_default();
    pairs
        .iter()
        .map(|pair| (text(&pair[0]), pair[1].as_str().map(str::to_string)))
        .collect()
}

fn schema(line: &[Json]) -> (Schema, Vec<String>) {
    (
        Schema {
            name: text(&line[1]),
            attributes: attributes(&line[2]),
        },
        strings(&line[3]),
    )
}

fn read(tables: &mut Tables, line: &[Json]) {
    match line[0].as_str().unwrap_or_default() {
        "dom" => {
            tables.dom.insert(text(&line[1]), line[2].as_bool().unwrap_or(false));
        }
        "aria" => tables.aria.push(Property {
            name: text(&line[1]),
            kind: text(&line[2]),
            values: line[3].as_array().cloned().unwrap_or_default(),
        }),
        "role" => tables.roles.push(Role {
            name: text(&line[1]),
            is_abstract: line[2].as_bool().unwrap_or(false),
            widget: line[3].as_bool().unwrap_or(false),
            required: strings(&line[4]),
            props: strings(&line[5]),
        }),
        "element-role" => tables.element_roles.push(schema(line)),
        "ax-element" => tables.element_objects.push(schema(line)),
        "ax" => {
            tables.object_types.insert(text(&line[1]), text(&line[2]));
        }
        "ax-roles" => {
            tables.object_roles.insert(text(&line[1]), strings(&line[2]));
        }
        "role-element" => {
            let tags = line[2].as_array().cloned().unwrap_or_default();
            let tags = tags
                .iter()
                .map(|tag| (text(&tag[0]), tag[1].as_array().map(|_| attributes(&tag[1]))))
                .collect();
            tables.role_elements.insert(text(&line[1]), tags);
        }
        _ => {}
    }
}

pub fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut tables = Tables::default();
        for line in include_str!("tables.jsonl").lines() {
            if let Ok(Json::Array(line)) = serde_json::from_str::<Json>(line) {
                read(&mut tables, &line);
            }
        }
        tables
    })
}
