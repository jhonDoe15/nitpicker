use super::super::values::{Value, names};
use super::super::walk::{Site, Walk};
use super::{Bind, Keys, Library, Lock, Source, bound, entities};
use crate::java::bytecode::annotations::Element;
use crate::java::bytecode::class::Method;
use crate::java::bytecode::descriptor::{object_name, returns};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::stale::bulk::{NATIVE_QUERY, QUERY};
use std::sync::Arc;

const LOCK: &str = "Lorg/springframework/data/jpa/repository/Lock;";
const MONGO: &str = "org/springframework/data/mongodb/repository/";
const BY_ID: &[&str] = &["findById", "getById", "getOne", "getReferenceById", "findOne"];
const SAVES: &[&str] = &["save", "saveAll", "saveAndFlush", "saveAllAndFlush", "saveAndFlushAll"];
const ENDINGS: &[&str] = &["Equals", "Is"];
const COMPARISONS: &[&str] = &[
    "Not",
    "In",
    "NotIn",
    "Between",
    "LessThan",
    "LessThanEqual",
    "GreaterThan",
    "GreaterThanEqual",
    "After",
    "Before",
    "IsNull",
    "Null",
    "IsNotNull",
    "NotNull",
    "Like",
    "NotLike",
    "StartingWith",
    "EndingWith",
    "Containing",
    "Contains",
    "True",
    "False",
    "IgnoreCase",
    "StartsWith",
    "EndsWith",
    "IsTrue",
    "IsFalse",
];
const CONTAINERS: &[&str] = &[
    "java/util/",
    "org/springframework/data/domain/",
    "java/lang/Iterable",
    "java/lang/Object",
];

pub fn lock_mode(mode: Option<&str>) -> Lock {
    match mode {
        None => Lock::None,
        Some(mode) if mode.contains("PESSIMISTIC") => Lock::Jpa,
        Some(mode) if mode.ends_with("NONE") => Lock::None,
        Some(_) => Lock::Unclear,
    }
}

fn split_and(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut from = 0;
    for (at, _) in text.match_indices("And") {
        if at > from && text[at + 3..].starts_with(|letter: char| letter.is_uppercase()) {
            parts.push(&text[from..at]);
            from = at + 3;
        }
    }
    parts.push(&text[from..]);
    parts
}

fn derived(name: &str, arguments: &[Value]) -> Option<Keys> {
    let known = ["find", "get", "read", "query", "search", "stream"]
        .iter()
        .any(|start| name.starts_with(start));
    let at = name.find("By").filter(|_| known)?;
    let conditions = name[at + 2..].split("OrderBy").next().unwrap_or_default();
    let (mut keys, mut next) = (Keys::new(), 0);
    if conditions.contains("Or")
        && conditions
            .split("Or")
            .nth(1)
            .is_some_and(|rest| rest.starts_with(char::is_uppercase))
    {
        return Some(keys);
    }
    for part in split_and(conditions) {
        if COMPARISONS
            .iter()
            .any(|end| part.ends_with(end) && part.len() > end.len())
        {
            return Some(keys);
        }
        let bare = ENDINGS
            .iter()
            .find_map(|end| part.strip_suffix(end))
            .filter(|bare| !bare.is_empty())
            .unwrap_or(part);
        keys.push((names::plain(bare), arguments.get(next)?.clone()));
        next += 1;
    }
    Some(keys)
}

enum Result {
    Rows,
    Number,
    Other,
}

fn result(member: &Member, method: Option<&Method>, entity: &str) -> Result {
    let returned = returns(&member.desc);
    if entities::number(returned) {
        return Result::Number;
    }
    let Some(class) = object_name(returned) else {
        return Result::Other;
    };
    if class == entity {
        return Result::Rows;
    }
    if !CONTAINERS.iter().any(|package| class.starts_with(package)) {
        return Result::Other;
    }
    let signature = method.and_then(|method| method.signature.as_deref()).map(returns);
    match signature {
        None => Result::Rows,
        Some(text) if text.contains(&format!("L{entity};")) || text.contains("TT;") => Result::Rows,
        Some(text)
            if ["Integer;", "Long;", "BigDecimal;"]
                .iter()
                .any(|number| text.contains(number)) =>
        {
            Result::Number
        }
        Some(_) => Result::Other,
    }
}

impl Walk<'_> {
    pub fn repository_library(&self, repository: &str, entity: &str) -> Option<Library> {
        let ancestors = self.program().index.ancestors(repository);
        let mongo = ancestors.order.iter().any(|name| name.starts_with(MONGO));
        if mongo {
            Some(Library::Mongo)
        } else {
            self.world.tables.library(entity)
        }
    }

    fn declared_query(&self, member: &Member) -> Option<(Arc<crate::java::effects::classes::store::Loaded>, usize)> {
        self.program().declaration(&member.owner, &member.name, &member.desc)
    }

    pub fn repository_call(&mut self, at: Site, member: &Member, arguments: &[Value]) -> Option<Value> {
        let entity = self.world.repositories.entity(&member.owner)?;
        let library = self.repository_library(&member.owner, &entity)?;
        let found = self.declared_query(member);
        let method = found.as_ref().map(|(owner, method)| owner.method(*method));
        let annotation = |name: &str| method.and_then(|method| method.annotation(name));
        let arguments = arguments.get(1..).unwrap_or_default();
        if SAVES.contains(&&*member.name) && annotation(QUERY).is_none() {
            let saved = arguments.first()?.clone();
            self.save(&saved, library, at);
            return Some(saved);
        }
        if &*member.name == "delete" {
            self.delete(arguments.first()?, at);
        }
        let mode = annotation(LOCK).map(|lock| annotations::enum_value(Some(lock), "value").unwrap_or("?"));
        let native = annotation(NATIVE_QUERY);
        let query = native.or_else(|| annotation(QUERY));
        let is_rows = matches!(result(member, method, &entity), Result::Rows);
        let is_native = native.is_some() || annotations::value(query, "nativeQuery") == Some(&Element::Boolean(true));
        let source = Source {
            library,
            entity: Some(&entity),
            table: &entity,
            parts: is_rows,
            lock: lock_mode(mode),
            native: is_native,
        };
        if let (Some(method), Some(query)) = (method, query.filter(|_| library == Library::Jpa)) {
            let text = annotations::strings(Some(query), "value");
            let text = text.first().map_or("", String::as_str);
            let bind = |name: &str| bound(method, arguments, name);
            return Some(self.written_query(text, &source, &bind, at));
        }
        if query.is_some() {
            return Some(self.make(None));
        }
        let keys = self.derived_keys(member, method.is_some(), arguments, &entity);
        let Some(keys) = keys.filter(|_| is_rows) else {
            return Some(self.make(None));
        };
        let read = self.read(library, Some(&entity), &entity, keys);
        Some(self.add_read(read, source.lock))
    }

    /// The rows a query written in an annotation reads, or what it changes.
    fn written_query(&mut self, text: &str, source: &Source, bind: Bind, at: Site) -> Value {
        let written = text.trim_start();
        if written.to_ascii_lowercase().starts_with("select") || written.starts_with("from") {
            return self.select(text, source, bind);
        }
        self.update(text, source, bind, at);
        self.make(None)
    }

    /// The columns the name of a method selects rows by. A declared method whose name says nothing may take a lock.
    fn derived_keys(&mut self, member: &Member, declared: bool, arguments: &[Value], entity: &str) -> Option<Keys> {
        let by_id = BY_ID.contains(&&*member.name) && arguments.len() == 1;
        let keys = if by_id {
            let id = self.world.tables.id(entity).unwrap_or_else(|| "id".to_string());
            Some(vec![(names::plain(&id), arguments[0].clone())])
        } else if declared {
            derived(&member.name, arguments)
        } else {
            member.name.starts_with("find").then(Keys::new)
        };
        let unseen = declared && keys.is_none();
        if unseen
            && !["count", "exists", "delete", "remove"]
                .iter()
                .any(|start| member.name.starts_with(start))
        {
            self.locked = true;
        }
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn columns(name: &str) -> Option<Vec<String>> {
        let arguments = [Value::Parameter(1), Value::Parameter(2)];
        derived(name, &arguments).map(|keys| keys.into_iter().map(|(column, _)| column).collect())
    }

    #[test]
    fn keys_of_a_derived_query() {
        let of = |names: &[&str]| Some(names.iter().map(ToString::to_string).collect::<Vec<_>>());
        assert_eq!(columns("findByUserId"), of(&["userid"]));
        assert_eq!(
            columns("findFirstByUserIdAndKindOrderByCreatedAtDesc"),
            of(&["userid", "kind"])
        );
        assert_eq!(columns("findByAndroidId"), of(&["androidid"]));
        assert_eq!(columns("findByUserIdOrKind"), of(&[]));
        assert_eq!(columns("findByUserIdAndPointsGreaterThan"), of(&["userid"]));
        assert_eq!(columns("lockAccount"), None);
    }
}
