//! A rule ready to run. Each rule of a kept set (`prepared`) is parsed once, and every worker thread runs a
//! copy of the result.
use super::super::coded;
use super::super::xpath::parse::Expr;
use super::super::xpath::value::{Bound, Env, Item, Seq};
use super::{Written, shared_concept};
use std::collections::BTreeMap;

pub struct Compiled {
    pub name: String,
    pub message: String,
    pub port: Option<coded::Port>,
    /// UnnecessaryWarningSuppression: runs after every other rule of a file.
    pub last: bool,
    pub values: BTreeMap<String, String>,
    pub query: Result<Expr, String>,
    pub suppress: Option<Result<Expr, String>>,
    pub properties: Env,
}

impl Compiled {
    pub fn new(rule: &Written, query: Result<Expr, String>, suppress: Option<Result<Expr, String>>) -> Compiled {
        Compiled {
            name: rule.name.clone(),
            message: rule.message.clone(),
            port: coded::port(&rule.port).or_else(|| shared_concept(rule)),
            last: rule.port == coded::suppressions::CLASS,
            values: rule
                .properties
                .iter()
                .map(|(name, property)| (name.clone(), property.value.clone()))
                .collect(),
            query,
            suppress,
            properties: bound(rule),
        }
    }

    /// The same rule with nothing shared with this one.
    pub fn copy(&self) -> Compiled {
        let own = |(slot, value): &(u32, Bound)| match value {
            Bound::Now(value) => (*slot, Bound::Now(value.unshared())),
            Bound::Later(_) => unreachable!("a property is bound when the rule is compiled"),
        };
        Compiled {
            name: self.name.clone(),
            message: self.message.clone(),
            port: self.port,
            last: self.last,
            values: self.values.clone(),
            query: self.query.clone(),
            suppress: self.suppress.clone(),
            properties: self.properties.iter().map(own).collect(),
        }
    }
}

/// The properties of a rule as the variables its query reads.
fn bound(rule: &Written) -> Env {
    rule.properties
        .values()
        .enumerate()
        .map(|(slot, property)| {
            let value = match property.kind.as_str() {
                "Boolean" => Item::Flag(property.value.trim() == "true"),
                "Integer" | "Long" => Item::Whole(property.value.trim().parse().unwrap_or(0)),
                // A list is a sequence of its entries, written with commas between them.
                kind if kind.starts_with("List[") => {
                    let entries = property
                        .value
                        .split(',')
                        .map(str::trim)
                        .filter(|entry| !entry.is_empty());
                    return (slot as u32, Bound::Now(Seq::from(entries.map(Item::text).collect())));
                }
                _ => Item::text(&property.value),
            };
            (slot as u32, Bound::Now(Seq::One(value)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Compiled, Written};
    use crate::java::pmd::xpath::parse::{Expr, Parser};
    use crate::java::pmd::xpath::value::{Bound, Item, Seq};
    use std::sync::Arc;

    fn texts(rule: &Compiled) -> (&Arc<str>, &Arc<str>) {
        let Ok(Expr::Text(literal)) = &rule.query else {
            panic!("a literal")
        };
        let Bound::Now(Seq::One(Item::Text(property))) = &rule.properties[0].1 else {
            panic!("a text")
        };
        (&literal.0, property)
    }

    #[test]
    fn a_copy_shares_no_text_with_its_source() {
        let written = serde_json::json!({"name": "R", "properties": {"p": {"value": "v"}}});
        let written: Written = serde_json::from_value(written).expect("rule");
        let query = Parser::parse("'x'", Vec::new()).map(|(query, _)| query);
        let rule = Compiled::new(&written, query, None);
        let copy = rule.copy();
        assert_eq!(texts(&rule), texts(&copy));
        assert!(!Arc::ptr_eq(texts(&rule).0, texts(&copy).0));
        assert!(!Arc::ptr_eq(texts(&rule).1, texts(&copy).1));
    }
}
