mod model;
mod project;
mod shape;
mod text;

use super::compare::{rewritten, word};
use super::{Finding, Source};
use model::Property;
use project::{Project, Reached, Stored};
use text::capitalized;

pub const RULE: &str = "persisted-json-changed";

const OWN_MAPPER: [&str; 5] = [
    "io.quarkus",
    "tools.jackson",
    "FormatMapper",
    "json_format_mapper",
    "FAIL_ON_UNKNOWN_PROPERTIES",
];

struct Change {
    names: Vec<String>,
    harm: String,
}

struct Compared<'a> {
    before: &'a Project,
    after: &'a Project,
    strict: bool,
    changes: &'a [&'a Source],
}

impl Compared<'_> {
    /// The changes to the types a column stores that no statement makes up for.
    fn findings(&self, then: &Stored, now: &Stored, field: &str) -> Vec<Finding> {
        let (entity, column) = (&now.root.entity, &now.root.column);
        let mut found = Vec::new();
        for (name, now) in &now.types {
            let changes = then.types.get(name).map_or_default(|was| self.changes(was, now));
            let lasting = changes
                .into_iter()
                .filter(|change| !rewritten(self.changes, column, &change.names));
            found.extend(lasting.map(|change| Finding {
                file: now.path.to_string(),
                line: now.value.line,
                message: format!(
                    "{} is stored as JSON in {entity}.{field}, and this change {}. Rows already stored \
                     no longer load as written. Accept the old form, or add a migration that \
                     rewrites the column.",
                    now.value.name, change.harm,
                ),
            }));
        }
        found
    }

    fn changes(&self, then: &Reached, now: &Reached) -> Vec<Change> {
        let kept = |property: &Property| {
            now.value
                .properties
                .iter()
                .any(|other| other.name == property.name || other.aliases.contains(&property.name))
        };
        let gone: Vec<&Property> = then
            .value
            .properties
            .iter()
            .filter(|property| !kept(property))
            .collect();
        let new: Vec<&Property> = now
            .value
            .properties
            .iter()
            .filter(|property| !then.value.properties.iter().any(|other| other.name == property.name))
            .collect();
        let mut found = Vec::new();
        for old in &gone {
            let upper = capitalized(&old.name);
            let accessor = ["get", "set", "is"]
                .iter()
                .any(|verb| now.value.text.contains(&format!(" {verb}{upper}(")));
            let listed = then.value.text.contains("@JsonIgnoreProperties")
                && then.value.text.contains(&format!("\"{}\"", old.name));
            if accessor || listed || word(&now.value.text, &old.name) {
                continue;
            }
            let same = |list: &[&Property]| list.iter().filter(|one| one.written == old.written).count();
            let renamed = new.iter().find(|one| one.written == old.written);
            let harm = match renamed {
                Some(to) if same(&gone) == 1 && same(&new) == 1 => {
                    format!("renames {} to {}", old.name, to.name)
                }
                _ if self.strict && !now.value.ignores_unknown && !then.value.text.contains("@JsonIgnore") => {
                    format!("removes {}", old.name)
                }
                _ => continue,
            };
            found.push(Change {
                names: vec![old.name.clone()],
                harm,
            });
        }
        for old in &then.value.properties {
            let Some(kept) = now.value.properties.iter().find(|one| one.name == old.name) else {
                continue;
            };
            let first = self.before.form(then.path, &then.value.name, &old.written);
            let second = self.after.form(now.path, &now.value.name, &kept.written);
            if let (Some(first), Some(second)) = (first, second)
                && first != second
            {
                found.push(Change {
                    names: vec![old.name.clone()],
                    harm: format!("changes {} from {} to {}", old.name, old.written, kept.written),
                });
            }
        }
        found
    }
}

pub fn findings(base: &[Source], head: &[Source], changes: &[&Source]) -> Vec<Finding> {
    let mapped = |source: &Source| source.text.contains("SqlTypes.JSON") || source.text.contains("AttributeConverter");
    if !head.iter().any(mapped) {
        return Vec::new();
    }
    let own_mapper = head
        .iter()
        .any(|source| OWN_MAPPER.iter().any(|mark| source.text.contains(mark)));
    let (before, after) = (Project::read(base), Project::read(head));
    let old = before.stored();
    let mut found: Vec<Finding> = Vec::new();
    for (key, now) in after.stored() {
        let then = old.get(&key).filter(|then| then.root.native == now.root.native);
        let Some(then) = then else { continue };
        let compared = Compared {
            before: &before,
            after: &after,
            strict: now.root.native && !own_mapper,
            changes,
        };
        for finding in compared.findings(then, &now, key.2) {
            let same =
                |one: &Finding| one.file == finding.file && one.line == finding.line && one.message == finding.message;
            if !found.iter().any(same) {
                found.push(finding);
            }
        }
    }
    found
}
