//! The bulk updates a repository declares: a `@Modifying` JPA query that sets fields of the one row its `where` names
//! by identifier.
use crate::java::bytecode::annotations::Element;
use crate::java::bytecode::class::Method;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated, find};
use crate::java::effects::deleted::{simple, snake};
use crate::java::effects::flow::program::Program;
use crate::java::effects::jpa::entities::Entities;
use regex::Regex;
use std::sync::LazyLock;

pub const QUERY: &str = "Lorg/springframework/data/jpa/repository/Query;";
pub const NATIVE_QUERY: &str = "Lorg/springframework/data/jpa/repository/NativeQuery;";
pub const MODIFYING: &str = "Lorg/springframework/data/jpa/repository/Modifying;";
const PARAM: &str = "Lorg/springframework/data/repository/query/Param;";
pub const ENTITY: &[&str] = &["Ljakarta/persistence/Entity;", "Ljavax/persistence/Entity;"];
pub const ID: &[&str] = &["Ljakarta/persistence/Id;", "Ljavax/persistence/Id;"];
const TABLE: &[&str] = &["Ljakarta/persistence/Table;", "Ljavax/persistence/Table;"];
const COLUMN: &[&str] = &["Ljakarta/persistence/Column;", "Ljavax/persistence/Column;"];

static UPDATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)^\s*update\s+([\w.#{}"`]+)(?:\s+as)?(?:\s+(\w+))?\s+set\s+(.*?)\s+where\s+(.*?)[\s;]*$"#)
        .expect("pattern")
});
static TARGET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(\w+)\s*\.\s*)?(\w+)\s*=[^=]").expect("pattern"));
static EQUAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:(\w+)\s*\.\s*)?(\w+)\s*=\s*([:?]\w+)|([:?]\w+)\s*=\s*(?:(\w+)\s*\.\s*)?(\w+))$")
        .expect("pattern")
});

/// One update of one row: the entity, the fields it sets, and the argument that holds the row's identifier.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub entity: String,
    pub sets: Vec<String>,
    pub argument: usize,
    /// The query empties the persistence context it runs in.
    pub clears: bool,
}

/// The parts of `text` between the separators that stand outside parentheses and quotes.
pub fn split<'t>(text: &'t str, separator: &str) -> Vec<&'t str> {
    let (mut parts, mut depth, mut quoted, mut from) = (Vec::new(), 0i32, false, 0);
    let word = |byte: Option<&u8>| byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\'' => quoted = !quoted,
            b'(' if !quoted => depth += 1,
            b')' if !quoted => depth -= 1,
            _ => {}
        }
        let end = at + separator.len();
        let here = !quoted
            && depth == 0
            && bytes
                .get(at..end)
                .is_some_and(|found| found.eq_ignore_ascii_case(separator.as_bytes()));
        let whole = separator == "," || !(word(at.checked_sub(1).and_then(|at| bytes.get(at))) || word(bytes.get(end)));
        if here && whole {
            parts.push(&text[from..at]);
            (from, at) = (end, end);
        } else {
            at += 1;
        }
    }
    parts.push(&text[from..]);
    parts
}

/// The alias (when written) and the property or column a comparison with a parameter names, and the parameter.
pub fn comparison(text: &str) -> Option<(Option<&str>, &str, &str)> {
    let mut bare = text.trim();
    while let Some(inner) = bare.strip_prefix('(').and_then(|rest| rest.strip_suffix(')')) {
        bare = inner.trim();
    }
    let found = EQUAL.captures(bare)?;
    let part = |at: usize| found.get(at).map(|part| part.as_str());
    match (part(2), part(3)) {
        (Some(property), Some(parameter)) => Some((part(1), property, parameter)),
        _ => Some((part(5), part(6)?, part(4)?)),
    }
}

/// The position of the method parameter a query parameter (`:name`, `?1`) stands for.
pub fn position(method: &Method, parameter: &str) -> Option<usize> {
    if let Some(number) = parameter.strip_prefix('?') {
        return number.parse::<usize>().ok()?.checked_sub(1);
    }
    let name = parameter.strip_prefix(':')?;
    let lists = [
        &method.visible_parameter_annotations,
        &method.invisible_parameter_annotations,
    ];
    let named = |at: usize| {
        let found = lists
            .iter()
            .find_map(|list| list.get(at).and_then(|own| find(PARAM, own, &[])));
        annotations::strings(found, "value").first().cloned()
    };
    let declared = |at: usize| {
        method
            .parameters
            .get(at)
            .and_then(|(name, _)| name.as_ref().map(ToString::to_string))
    };
    (0..descriptor::argument_count(&method.desc))
        .find(|at| named(*at).or_else(|| declared(*at)).as_deref() == Some(name))
}

struct Column {
    name: String,
    column: Option<String>,
    id: bool,
}

pub struct Bulks<'a> {
    pub program: &'a Program,
    pub entities: &'a Entities<'a>,
}

/// Whether the annotation empties the persistence context after the query. A value that is no literal counts.
fn clearing(method: &Method) -> bool {
    let modifying = method.annotation(MODIFYING);
    annotations::value(modifying, "clearAutomatically").is_some_and(|value| *value != Element::Boolean(false))
}

impl Bulks<'_> {
    /// Whether the call runs a query that empties the persistence context.
    pub fn clears(&self, call: &Member) -> bool {
        let found = self.program.declaration(&call.owner, &call.name, &call.desc);
        found.is_some_and(|(owner, method)| clearing(owner.method(method)))
    }

    /// The update a call runs, given the entity its repository keeps.
    pub fn update(&self, call: &Member, entity: Option<&str>) -> Option<Update> {
        let (owner, method) = self.program.declaration(&call.owner, &call.name, &call.desc)?;
        let method = owner.method(method);
        if method.annotation(MODIFYING).is_none() {
            return None;
        }
        let native = method.annotation(NATIVE_QUERY);
        let query = native.or_else(|| method.annotation(QUERY));
        let native = native.is_some() || annotations::value(query, "nativeQuery") == Some(&Element::Boolean(true));
        let text = annotations::strings(query, "value").into_iter().next()?;
        let found = UPDATE.captures(&text)?;
        let entity = self.named(&found[1], entity?, native)?;
        let alias = found.get(2).map(|alias| alias.as_str());
        let known = |written: Option<&str>| written.is_none() || written == alias || written == Some(&found[1]);
        let mut sets = Vec::new();
        for part in split(&found[3], ",") {
            let target = TARGET.captures(part.trim())?;
            if !known(target.get(1).map(|alias| alias.as_str())) {
                return None;
            }
            sets.push(self.property(&entity, &target[2], native)?);
        }
        let conditions = split(&found[4], "and");
        if split(&found[4], "or").len() > 1 || sets.is_empty() {
            return None;
        }
        let argument = conditions.iter().find_map(|condition| {
            let (written, name, parameter) = comparison(condition)?;
            let property = if native {
                self.property(&entity, name, true)?
            } else {
                name.to_string()
            };
            (known(written) && self.is_id(&entity, &property))
                .then(|| position(method, parameter))
                .flatten()
        })?;
        Some(Update {
            entity,
            sets,
            argument,
            clears: clearing(method),
        })
    }

    /// Whether a property is the whole identifier; `id` names it in JPQL whatever its real name is.
    pub fn is_id(&self, entity: &str, property: &str) -> bool {
        let fields = self.fields(entity);
        if fields.iter().filter(|field| field.id).count() > 1 {
            return false;
        }
        let mut letters = property.chars();
        let getter = letters
            .next()
            .map(|first| format!("get{}{}", first.to_uppercase(), letters.as_str()));
        getter.is_some_and(|getter| self.entities.identifier(entity, &getter))
            || property == "id" && !fields.iter().any(|field| field.name == "id")
    }

    /// The entity a query updates, when it is the one its repository keeps.
    fn named(&self, written: &str, entity: &str, native: bool) -> Option<String> {
        let class = &self.program.index.node(entity)?.class;
        let bare = written.trim_matches(['"', '`']).rsplit('.').next().unwrap_or(written);
        let given = |descs: &[&str]| {
            annotations::strings(class.any_annotation(descs), "name")
                .into_iter()
                .next()
        };
        let name = given(ENTITY)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| simple(entity));
        let same = if native {
            let table = given(TABLE)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| snake(&name));
            table.eq_ignore_ascii_case(bare)
        } else {
            written == "#{#entityName}" || bare == name || written.replace('.', "/") == entity
        };
        same.then(|| entity.to_string())
    }

    /// The fields of an entity and its superclasses with the column names written on them.
    fn fields(&self, entity: &str) -> Vec<Column> {
        let ancestors = self.program.index.ancestors(entity);
        let mut found = Vec::new();
        for kind in std::iter::once(entity).chain(ancestors.order.iter().map(|name| &**name)) {
            let Some(header) = self.program.index.library(kind) else {
                continue;
            };
            for field in header.class().map_or(&[][..], |class| &class.fields) {
                let column = annotations::strings(field.any_annotation(COLUMN), "name")
                    .into_iter()
                    .next();
                let id = field.any_annotation(ID).is_some();
                found.push(Column {
                    name: field.name.to_string(),
                    column: column.filter(|name| !name.is_empty()),
                    id,
                });
            }
        }
        found
    }

    /// The field a JPQL property or a native column belongs to.
    fn property(&self, entity: &str, written: &str, native: bool) -> Option<String> {
        let fields = self.fields(entity);
        let matches = |Column { name, column, .. }: &&Column| match (native, column) {
            (false, _) => name == written,
            (true, Some(column)) => column.eq_ignore_ascii_case(written),
            (true, None) => snake(name).eq_ignore_ascii_case(written) || name.eq_ignore_ascii_case(written),
        };
        fields.iter().find(matches).map(|field| field.name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::{UPDATE, comparison, split};

    #[test]
    fn conditions_outside_parentheses_and_quotes() {
        assert_eq!(
            split("a.id = :id AND (a.x = 1 or a.y = 2)", "and"),
            ["a.id = :id ", " (a.x = 1 or a.y = 2)"]
        );
        assert_eq!(split("a.id = :id and a.name = 'x or y'", "or").len(), 1);
        assert_eq!(split("a.brand = :orbit", "or").len(), 1);
        assert_eq!(split("a.id = :id or a.open = true", "or").len(), 2);
    }

    #[test]
    fn comparisons_with_a_parameter() {
        assert_eq!(comparison(" a.id = :id "), Some((Some("a"), "id", ":id")));
        assert_eq!(comparison("(?1 = id)"), Some((None, "id", "?1")));
        assert_eq!(comparison("a.id <> :id"), None);
        assert_eq!(comparison("a.owner.id = :id"), None);
    }

    #[test]
    fn updates_with_and_without_an_alias() {
        let parts = |text| {
            let found = UPDATE.captures(text).expect("update");
            (
                found.get(2).map(|alias| alias.as_str().to_string()),
                found[3].to_string(),
                found[4].to_string(),
            )
        };
        let alias = |name: &str| Some(name.to_string());
        assert_eq!(
            parts("UPDATE Note n\n SET n.a = 1\n WHERE n.id = :id;"),
            (alias("n"), "n.a = 1".into(), "n.id = :id".into())
        );
        assert_eq!(
            parts("update notes set a = 1 where id = ?1"),
            (None, "a = 1".into(), "id = ?1".into())
        );
        assert_eq!(parts("update Note as n set n.a = 1 where n.id = ?1").0, alias("n"));
    }
}
