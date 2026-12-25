use super::parse::parse;
use super::{AttrOp, AttrValue, Op, Sel};
use serde_json::{Value as Json, json};

fn number(value: f64) -> Json {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

fn side(sel: &(Sel, bool)) -> Json {
    let mut tree = tree(&sel.0);
    if sel.1 {
        tree["subject"] = json!(true);
    }
    tree
}

fn tree(sel: &Sel) -> Json {
    let list = |kind: &str, list: &[Sel]| json!({"type": kind, "selectors": list.iter().map(tree).collect::<Vec<_>>()});
    match sel {
        Sel::Wildcard => json!({"type": "wildcard", "value": "*"}),
        Sel::Identifier(value) => json!({"type": "identifier", "value": value}),
        Sel::ExactNode => json!({"type": "exactNode"}),
        Sel::Field(name) => json!({"type": "field", "name": name}),
        Sel::Matches(inner) => list("matches", inner),
        Sel::Compound(inner) => list("compound", inner),
        Sel::Not(inner) => list("not", inner),
        Sel::Has(inner) => list("has", inner),
        Sel::Binary { op, left, right } => {
            let kind = match op {
                Op::Child => "child",
                Op::Descendant => "descendant",
                Op::Sibling => "sibling",
                Op::Adjacent => "adjacent",
            };
            json!({"type": kind, "left": side(left), "right": side(right)})
        }
        Sel::Attribute { name, op, value } => {
            let mut found = json!({"type": "attribute", "name": name});
            if let (Some(op), Some(value)) = (op, value) {
                found["operator"] = json!(match op {
                    AttrOp::Equal => "=",
                    AttrOp::NotEqual => "!=",
                    AttrOp::Below => "<",
                    AttrOp::AtMost => "<=",
                    AttrOp::Above => ">",
                    AttrOp::AtLeast => ">=",
                });
                found["value"] = match value {
                    AttrValue::Text(text) => json!({"type": "literal", "value": text}),
                    AttrValue::Number(value) => json!({"type": "literal", "value": number(*value)}),
                    AttrValue::Type(kind) => json!({"type": "type", "value": kind}),
                    AttrValue::Regex { pattern, flags } => {
                        json!({"type": "regexp", "value": {"regex": pattern, "flags": flags}})
                    }
                };
            }
            found
        }
        Sel::Nth { index, last } => {
            json!({"type": if *last { "nth-last-child" } else { "nth-child" }, "index": {"type": "literal", "value": index}})
        }
        Sel::Class(name) => json!({"type": "class", "name": name}),
    }
}

/// esquery marks the subject on any sequence; only the sides of a combinator read it.
fn without_loose_subjects(tree: &mut Json, kept: bool) {
    let Json::Object(fields) = tree else { return };
    if !kept {
        fields.remove("subject");
    }
    let binary = matches!(
        fields.get("type").and_then(Json::as_str),
        Some("child" | "descendant" | "sibling" | "adjacent")
    );
    for (key, value) in fields.iter_mut() {
        match value {
            Json::Array(items) => items.iter_mut().for_each(|item| without_loose_subjects(item, false)),
            other => without_loose_subjects(other, binary && (key == "left" || key == "right")),
        }
    }
}

#[test]
fn parses_selectors_as_esquery_does() {
    let cases: Vec<(String, String)> = serde_json::from_str(include_str!("trees.json")).expect("trees");
    for (selector, expected) in cases {
        let found = match parse(&selector) {
            None => json!("ERROR"),
            Some(None) => Json::Null,
            Some(Some(sel)) => tree(&sel),
        };
        let mut expected: Json = serde_json::from_str(&expected).expect("tree");
        without_loose_subjects(&mut expected, false);
        assert_eq!(found, expected, "{selector}");
    }
}
