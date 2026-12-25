//! The locks Lombok's `@Synchronized`, `@Locked`, `@Locked.Read` and `@Locked.Write` hold around a method body, and
//! the lock fields Lombok adds for them: `$lock`, or `$LOCK` on a static method, unless the class declares the field.
use super::model::{ClassInfo, Field, Type, flag};
use super::scope::Resolver;
use crate::engine::source::children;
use crate::java::fields::Fields;
use crate::java::helpers::{has_modifier, modifiers};
use tree_sitter::Node;

/// What a lock annotation makes Lombok hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LockKind {
    /// `@Synchronized`: a `synchronized` block on the field.
    Monitor,
    /// `@Locked`: `lock()` before a `try` whose `finally` calls `unlock()`.
    Lock,
    /// `@Locked.Read`: the same on `readLock()`.
    Read,
    /// `@Locked.Write`: the same on `writeLock()`.
    Write,
}

impl LockKind {
    /// The method Lombok calls on the lock field for the lock it takes and releases.
    pub fn accessor(self) -> Option<&'static str> {
        match self {
            LockKind::Read => Some("readLock"),
            LockKind::Write => Some("writeLock"),
            _ => None,
        }
    }
}

/// The lock of one method: the field it names, and whether Lombok adds that field when the class lacks it.
#[derive(Clone, Debug)]
pub struct LombokLock {
    pub kind: LockKind,
    pub name: String,
    pub made: bool,
}

const NAMES: &[(&str, LockKind)] = &[
    ("lombok.Synchronized", LockKind::Monitor),
    ("lombok.Locked", LockKind::Lock),
    ("lombok.Locked.Read", LockKind::Read),
    ("lombok.Locked.Write", LockKind::Write),
];

impl Resolver<'_> {
    /// The full name of a Lombok lock annotation as written.
    fn lock_annotation(&self, method: Node, annotation: Node) -> Option<LockKind> {
        let written = self.file.text_of(annotation.field("name")?);
        let resolved = self.class_name(method, written).map(|name| name.replace('$', "."));
        let statics = || {
            let single = self.scope.static_single.get(written).into_iter().flatten();
            let wide = self.scope.static_on_demand.iter().chain(&self.scope.on_demand);
            let owner = single.chain(wide).find(|owner| owner.as_str() == "lombok.Locked");
            owner.map(|owner| format!("{owner}.{written}"))
        };
        let outer = written.split('.').next().unwrap_or(written);
        let full = resolved
            .filter(|name| name.starts_with("lombok."))
            .or_else(|| match outer {
                "Synchronized" | "Locked" if self.lombok_name(outer, outer) => Some(format!("lombok.{written}")),
                _ if written.starts_with("lombok.") => Some(written.to_string()),
                _ => statics(),
            })?;
        NAMES.iter().find(|(name, _)| *name == full).map(|(_, kind)| *kind)
    }

    /// The lock Lombok holds around the body of `method`; `None` without Lombok or such an annotation.
    pub fn lombok_lock(&self, method: Node) -> Option<LombokLock> {
        if !self.index.lombok || method.kind() != "method_declaration" || has_modifier(method, "abstract") {
            return None;
        }
        let annotations = modifiers(method).map(children).unwrap_or_default();
        let annotation = annotations
            .into_iter()
            .filter(|part| matches!(part.kind(), "marker_annotation" | "annotation"));
        let (annotation, kind) = annotation
            .filter_map(|part| Some((part, self.lock_annotation(method, part)?)))
            .next()?;
        let arguments = annotation
            .field("arguments")
            .map(|list| self.file.text_of(list))
            .unwrap_or_default();
        let value = arguments.split('"').nth(1).unwrap_or_default();
        let made = value.is_empty();
        let name = match () {
            _ if !made => value.to_string(),
            _ if has_modifier(method, "static") => "$LOCK".to_string(),
            _ => "$lock".to_string(),
        };
        Some(LombokLock { kind, name, made })
    }

    /// Adds the lock fields Lombok writes for the methods of a class body to `info`, which holds its own fields.
    pub fn lombok_lock_fields(&self, declaration: Node, info: &mut ClassInfo) {
        if !self.index.lombok {
            return;
        }
        let body = match declaration.kind() {
            "class_declaration" | "enum_declaration" => declaration.field("body"),
            "object_creation_expression" => children(declaration)
                .into_iter()
                .find(|part| part.kind() == "class_body"),
            _ => None,
        };
        let Some(body) = body else { return };
        let mut members = children(body);
        members.extend(
            members
                .clone()
                .into_iter()
                .filter(|child| child.kind() == "enum_body_declarations")
                .flat_map(children),
        );
        for method in members {
            let Some(lock) = self.lombok_lock(method).filter(|lock| lock.made) else {
                continue;
            };
            if info.fields.iter().any(|field| field.name == lock.name) {
                continue;
            }
            let kind = Type::class(match lock.kind {
                LockKind::Monitor => "java.lang.Object",
                LockKind::Lock => "java.util.concurrent.locks.Lock",
                LockKind::Read | LockKind::Write => "java.util.concurrent.locks.ReadWriteLock",
            });
            let statics = if lock.name == "$LOCK" { flag::STATIC } else { 0 };
            info.fields.push(Field {
                name: lock.name,
                kind: kind.clone(),
                generic: kind,
                constant: None,
                number: None,
                fixed: None,
                strict: false,
                is_private: true,
                mock: false,
                annotations: Vec::new(),
                guards: Vec::new(),
                folded: None,
                null_constant: false,
                type_marks: Vec::new(),
                flags: statics | flag::FINAL,
            });
        }
    }
}
