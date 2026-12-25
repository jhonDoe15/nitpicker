//! `handleMemberExpression` of `typescript/visitors/members.ts`, on the names a member expression goes through:
//! `a.b.c` uses `a.b` and `a.b.c` of an import `a`, or marks the members of an export of the same file.
use super::{Collector, OPAQUE, add};
use oxc_ast::ast::{Expression, TSTypeName};
use oxc_span::{GetSpan, Span};

/// The last property of a member expression.
#[derive(Clone)]
pub(super) enum Last {
    /// `.name`
    Static(String),
    /// `['name']`
    Literal(String),
    /// `[name]`
    Computed,
    /// `.#name`
    Private,
}

/// What a member expression is read from: an identifier and the plain properties after it.
pub(super) struct Path {
    pub(super) root: String,
    at: u32,
    pub(super) parts: Vec<String>,
}

impl Path {
    /// The path of `a.b.c`, or `None` when it does not start at an identifier or goes through anything else.
    pub(super) fn of(expression: &Expression) -> Option<Path> {
        let mut parts = Vec::new();
        let mut current = expression;
        while let Expression::StaticMemberExpression(member) = current {
            parts.push(member.property.name.to_string());
            current = &member.object;
        }
        parts.reverse();
        let Expression::Identifier(root) = current else {
            return None;
        };
        Some(Path {
            root: root.name.to_string(),
            at: root.span.start,
            parts,
        })
    }

    fn of_type(name: &TSTypeName) -> Option<Path> {
        let mut parts = Vec::new();
        let mut current = name;
        while let TSTypeName::QualifiedName(qualified) = current {
            parts.push(qualified.right.name.to_string());
            current = &qualified.left;
        }
        parts.reverse();
        let TSTypeName::IdentifierReference(root) = current else {
            return None;
        };
        Some(Path {
            root: root.name.to_string(),
            at: root.span.start,
            parts,
        })
    }
}

impl Collector<'_> {
    /// A member expression over `object`; `span` is the whole expression.
    pub(super) fn member(&mut self, object: &Expression, last: Last, span: Span) {
        if object
            .as_member_expression()
            .is_some_and(|inner| inner.object().as_member_expression().is_some())
        {
            self.chained.insert(object.span());
        }
        if let Some(path) = Path::of(object) {
            let is_chained = self.chained.contains(&span);
            self.member_of(&path, last, is_chained);
        }
    }

    /// The name after `extends` of an interface or `implements` of a class, which is a member expression in knip's
    /// tree: every member expression in it, outermost first.
    pub(super) fn heritage(&mut self, name: &TSTypeName) {
        let Some(whole) = Path::of_type(name) else { return };
        for length in (1..=whole.parts.len()).rev() {
            let parts = whole.parts[..length - 1].to_vec();
            let path = Path {
                root: whole.root.clone(),
                at: whole.at,
                parts,
            };
            let is_chained = length < whole.parts.len() && length >= 2;
            self.member_of(&path, Last::Static(whole.parts[length - 1].clone()), is_chained);
        }
    }

    fn member_of(&mut self, path: &Path, last: Last, is_chained: bool) {
        match path.parts.as_slice() {
            [] => self.direct_member(path, &last),
            [middle] => {
                if let Last::Static(name) = &last {
                    self.second_member(path, middle, name, is_chained);
                }
                self.container_member(&path.root, middle, &last);
            }
            [first, second] => {
                if let Last::Static(name) = &last {
                    let full = format!("{first}.{second}");
                    let refs = [first.clone(), full.clone(), format!("{full}.{name}")];
                    self.member_refs_of(path, &refs);
                }
            }
            _ => {}
        }
    }

    /// `name.last`, with the aliases of imports, which knip looks up even where the name is hidden.
    fn direct_member(&mut self, path: &Path, last: &Last) {
        let name = path.root.as_str();
        let named = match last {
            Last::Static(property) | Last::Literal(property) => Some(property.as_str()),
            Last::Computed | Last::Private => None,
        };
        let is_hidden = self.is_shadowed(name, path.at);
        if !is_hidden && let Some(local) = self.locals.get(name) {
            let (namespace, dynamic) = (local.namespace, local.dynamic);
            if matches!(last, Last::Computed) && namespace {
                return self.add_opaque(name);
            }
            match named.filter(|property| !property.is_empty()) {
                Some(property) if dynamic => self.add_used(name, property),
                Some(property) => self.add_ref(name, format!("{name}.{property}")),
                None => {}
            }
        } else if !is_hidden && let Last::Static(property) = last {
            self.member_refs.insert((name.to_string(), property.clone()));
        }
        let Some(aliases) = self.aliases.get(name) else { return };
        self.accessed.insert(name.to_string());
        let Some(property) = named.filter(|property| !property.is_empty()) else {
            return;
        };
        for (id, target) in aliases {
            if let Some(maps) = self.facts.internal.get_mut(target) {
                maps.refs.insert(format!("{id}.{property}"));
            }
        }
    }

    /// `root.middle.name`; an import `middle` read from another import uses `middle.name` as well.
    fn second_member(&mut self, path: &Path, middle: &str, name: &str, is_chained: bool) {
        let refs = [middle.to_string(), format!("{middle}.{name}")];
        let is_import = self.locals.contains_key(&path.root);
        let used = if is_import && is_chained { &refs[..1] } else { &refs[..] };
        self.member_refs_of(path, used);
        if is_import && !self.is_shadowed(&path.root, path.at) && !self.is_namespace(&path.root) {
            self.add_ref(middle, format!("{middle}.{name}"));
        }
    }

    fn member_refs_of(&mut self, path: &Path, members: &[String]) {
        if self.is_shadowed(&path.root, path.at) {
            return;
        }
        let is_import = self.locals.contains_key(&path.root);
        for member in members {
            match is_import {
                true => self.add_ref(&path.root, format!("{}.{member}", path.root)),
                false => {
                    self.member_refs.insert((path.root.clone(), member.clone()));
                }
            }
        }
    }

    /// `container.key.last` where `const container = { key: namespace }`.
    fn container_member(&mut self, container: &str, key: &str, last: &Last) {
        let Some(namespace) = self.containers.get(container).and_then(|keys| keys.get(key)).cloned() else {
            return;
        };
        let (Last::Static(name) | Last::Literal(name)) = last else {
            return;
        };
        if !name.is_empty() && self.maps_of_local(&namespace).is_some() {
            self.add_ref(&namespace, format!("{namespace}.{name}"));
            self.accessed_containers
                .insert((container.to_string(), key.to_string()));
        }
    }

    pub(super) fn add_used(&mut self, local: &str, name: &str) {
        let file = self.file;
        if let Some(maps) = self.maps_of_local(local) {
            add(&mut maps.import, name, file);
        }
    }

    pub(super) fn is_shadowed(&self, name: &str, at: u32) -> bool {
        self.scopes.hides(name, at) && !self.locals.get(name).is_some_and(|local| local.dynamic)
    }

    /// The end of `walkAST`: a namespace behind an alias or a container that nothing reads a member of counts as used
    /// whole.
    pub(super) fn settle_aliases(&mut self) {
        let unread = self.aliases.iter().filter(|(alias, _)| !self.accessed.contains(*alias));
        let aliased = unread
            .flat_map(|(_, ids)| ids)
            .map(|(id, _)| id)
            .filter(|id| self.is_namespace(id));
        let keys = self
            .containers
            .iter()
            .flat_map(|(name, keys)| keys.iter().map(move |(key, id)| (name, key, id)));
        let contained = keys
            .filter(|(name, key, _)| !self.accessed_containers.contains(&(name.to_string(), key.to_string())))
            .map(|(_, _, id)| id);
        let used: Vec<String> = aliased.chain(contained).cloned().collect();
        for name in used {
            self.add_opaque(&name);
        }
    }

    pub(super) fn add_opaque(&mut self, local: &str) {
        self.add_used(local, OPAQUE);
    }
}
