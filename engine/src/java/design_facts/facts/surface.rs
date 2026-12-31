//! What of a method is seen or run from outside.
use super::annotation_name;
use crate::java::design_facts::ast::{Id, Kind, PRIVATE, PUBLIC, text};
use crate::java::design_facts::model::{Method, MethodRef};
use crate::java::design_facts::resolve::{Project, Site};

const QUIET: &[&str] = &[
    "Override",
    "SuppressWarnings",
    "Deprecated",
    "SafeVarargs",
    "FunctionalInterface",
    "Nullable",
    "NonNull",
    "Nonnull",
    "NotNull",
    "CheckForNull",
    "VisibleForTesting",
    "CanIgnoreReturnValue",
    "CheckReturnValue",
    "Contract",
    "Generated",
    "Immutable",
    "ThreadSafe",
    "NotThreadSafe",
    "Beta",
];
const LOMBOK: &[&str] = &[
    "Getter",
    "Setter",
    "Data",
    "Value",
    "Builder",
    "ToString",
    "EqualsAndHashCode",
    "NoArgsConstructor",
    "AllArgsConstructor",
    "RequiredArgsConstructor",
    "Slf4j",
    "Log",
    "Log4j2",
    "CommonsLog",
    "Accessors",
    "FieldDefaults",
    "With",
    "Singular",
    "Cleanup",
    "SneakyThrows",
    "Synchronized",
    "Jacksonized",
    "Delegate",
    "Generated",
];
const QUIET_PACKAGES: &[&str] = &[
    "lombok.",
    "java.lang.",
    "org.jetbrains.annotations.",
    "org.checkerframework.",
    "org.jspecify.",
    "com.google.errorprone.annotations.",
    "javax.annotation.Nonnull",
    "javax.annotation.Nullable",
    "javax.annotation.CheckForNull",
    "jakarta.annotation.Nonnull",
    "jakarta.annotation.Nullable",
    "edu.umd.cs.findbugs.annotations.",
    "java.lang.annotation.",
];

/// A `public static void main` with no parameter or one `String[]`.
pub(crate) fn is_main(project: &Project, method: &Method) -> bool {
    method.name == "main"
        && method.is_static()
        && method.flags & PUBLIC != 0
        && method.returns_void(&project.ast)
        && match &method.params[..] {
            [] => true,
            [only] => only
                .ty
                .is_some_and(|ty| text::type_text(&project.ast, ty) == "String[]"),
            _ => false,
        }
}

impl Project<'_> {
    /// Public, and for a member type inside a type that is exported itself.
    pub(crate) fn type_exported(&self, index: usize) -> bool {
        let info = &self.types[index];
        let visible = self.ast.class(info.tree).mods.has(PUBLIC);
        match info.outer {
            None => visible,
            Some(outer) => (visible || self.types[outer].is_interface()) && self.type_exported(outer),
        }
    }

    pub(crate) fn exported(&self, method: MethodRef) -> bool {
        if !self.type_exported(method.owner) {
            return false;
        }
        let flags = self.method(method).flags;
        flags & PUBLIC != 0 || (self.types[method.owner].is_interface() && flags & PRIVATE == 0)
    }

    pub(crate) fn packaged(&self, method: MethodRef) -> bool {
        if self.exported(method) || self.method(method).flags & PRIVATE != 0 {
            return false;
        }
        let mut owner = Some(method.owner);
        while let Some(index) = owner {
            if self.ast.class(self.types[index].tree).mods.has(PRIVATE) {
                return false;
            }
            owner = self.types[index].outer;
        }
        true
    }

    /// Whether something outside the sources may call the method: a framework, the launcher or a supertype.
    pub(crate) fn entry(&self, reference: MethodRef) -> bool {
        let method = self.method(reference);
        let Some(tree) = method.tree else {
            return false;
        };
        let annotations = &self.ast.method(tree).mods.annotations;
        let owner = reference.owner;
        let class = &self.ast.class(self.types[owner].tree).mods.annotations;
        if self.framework_annotated(annotations, owner)
            || is_main(self, method)
            || (method.is_constructor() && self.framework_annotated(class, owner))
        {
            return true;
        }
        let object =
            method.is_equals() || (method.params.is_empty() && matches!(method.name.as_str(), "toString" | "hashCode"));
        if method.is_constructor() || method.is_static() || object {
            return false;
        }
        annotations
            .iter()
            .any(|annotation| annotation_name(&self.ast, *annotation) == "Override")
            || self.overridden(reference)
    }

    fn framework_annotated(&self, annotations: &[Id], owner: usize) -> bool {
        annotations.iter().any(|annotation| self.framework(*annotation, owner))
    }

    /// An annotation that is neither the sources' own nor one that only informs tools.
    fn framework(&self, annotation: Id, owner: usize) -> bool {
        let Kind::Annotation(name, _) = self.ast.kind(annotation) else {
            return false;
        };
        let Some(parts) = text::segments(&self.ast, *name) else {
            return false;
        };
        let simple = parts.last().map_or("", String::as_str);
        let info = &self.types[owner];
        let declared = [info.outer, Some(owner)].into_iter().any(|at| {
            self.resolve_tree(
                Some(*name),
                Site {
                    owner: at,
                    unit: info.unit,
                    type_vars: None,
                },
            )
            .is_some()
        });
        if QUIET.contains(&simple) || declared {
            return false;
        }
        let unit = &self.units[info.unit];
        if unit.lombok && (LOMBOK.contains(&parts[0].as_str()) || LOMBOK.contains(&simple)) {
            return false;
        }
        let full = if parts.len() > 1 {
            Some(parts.join("."))
        } else {
            unit.single.get(simple).cloned()
        };
        full.is_none_or(|full| !QUIET_PACKAGES.iter().any(|package| full.starts_with(package)))
    }
}
