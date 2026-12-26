//! Reads what a node must be related to: `inside`, `has`, `precedes` and `follows`.
use super::super::tree::{At, Item, Value};
use super::reader::Reader;
use super::{KEYS, Related, Relation, Stop};

fn kind_of(entries: &[(String, At, Item)]) -> Option<&str> {
    entries
        .iter()
        .find(|(key, _, _)| key == "kind")
        .and_then(|(_, _, item)| item.text())
}

pub fn relation(key: &str) -> Option<Relation> {
    match key {
        "inside" => Some(Relation::Inside),
        "has" => Some(Relation::Has),
        "precedes" => Some(Relation::Precedes),
        "follows" => Some(Relation::Follows),
        _ => None,
    }
}

impl Reader<'_> {
    /// The kind a matcher map names, by `kind` or by the root of its `pattern`.
    pub(super) fn owner(&self, entries: &[(String, At, Item)]) -> Option<String> {
        let pattern = entries
            .iter()
            .find(|(key, _, _)| key == "pattern")
            .and_then(|(_, _, item)| item.text());
        kind_of(entries)
            .map(str::to_string)
            .or_else(|| pattern.and_then(|source| self.language.pattern(source).ok().flatten()))
    }

    pub(super) fn related(&mut self, relation: Relation, item: &Item, outer: Option<&str>) -> Option<Related> {
        let Value::Map(entries) = &item.value else {
            return self.problem(
                item.at,
                format!("a matcher is a map with {KEYS}; this is {}", item.describe()),
            );
        };
        let stop = match entries.iter().find(|(key, _, _)| key == "stopBy") {
            None => Some(Stop::End),
            Some((_, _, value)) => match value.text() {
                Some("neighbor") => Some(Stop::Neighbor),
                Some("end") => Some(Stop::End),
                Some(other) => self.problem(
                    value.at,
                    format!("`stopBy` is neighbor, end or a matcher, not `{other}`"),
                ),
                None => self.matcher(value).map(|matcher| Stop::At(Box::new(matcher))),
            },
        };
        let field = entries
            .iter()
            .find(|(key, _, _)| key == "field")
            .and_then(|(_, place, value)| self.field(relation, *place, value, entries, outer));
        let fielded = entries.iter().any(|(key, _, _)| key == "field");
        let alone = fielded && entries.iter().all(|(key, _, _)| key == "field" || key == "stopBy");
        let matcher = if alone {
            None
        } else {
            Some(self.entries(item.at, entries, &["stopBy", "field"]))
        };
        match (matcher, stop) {
            (Some(None), _) | (_, None) => None,
            _ if fielded && field.is_none() => None,
            (matcher, Some(stop)) => Some(Related {
                matcher: matcher.flatten(),
                stop,
                field,
            }),
        }
    }

    fn field(
        &mut self,
        relation: Relation,
        at: At,
        item: &Item,
        entries: &[(String, At, Item)],
        outer: Option<&str>,
    ) -> Option<String> {
        let name = self.text("field", item)?;
        if !self.language.has_fields() {
            return self.problem(
                at,
                format!(
                    "{} trees have no named fields; match the child with `has` and `kind`",
                    self.language.tree()
                ),
            );
        }
        if !matches!(relation, Relation::Has | Relation::Inside) {
            return self.problem(at, "`field` belongs inside `has` or `inside`".into());
        }
        let owner = if relation == Relation::Has {
            outer.map(str::to_string)
        } else {
            self.owner(entries)
        };
        let owner = owner.as_deref();
        if self.language.knows_field(owner, name) {
            return Some(name.to_string());
        }
        let message = match owner {
            Some(kind) => format!("`{kind}` has no field `{name}`"),
            None => format!("`{name}` is no field of any {} node", self.language.tree()),
        };
        self.problem(item.at, message)
    }
}
