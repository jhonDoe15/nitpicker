//! The variables and references typescript-eslint's scope manager gives `ExhaustiveDeps.ts`, answered from oxc's
//! resolution on the view: each variable's definitions, scope and references (with the scope each is read from and
//! its `writeExpr`), the variables each scope declares, and the implicit `arguments` of plain functions.
use crate::typescript::rules::atomic_updates::patterns::{binding_writes, reference_writes};
use crate::typescript::rules::react_hooks::scopes::{FUNCTIONS, Kind, Scope, Tree};
use crate::typescript::rules::support::scope::{Def, Scopes};
use crate::typescript::rules::support::view::{Node, View};
use oxc_semantic::SymbolId;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum VarKey {
    Symbol(SymbolId),
    /// The `arguments` a plain function declares, by the function's node.
    Arguments(u32),
}

#[derive(Clone, Copy)]
pub struct Ref<'v> {
    pub identifier: Node<'v>,
    pub from: Scope<'v>,
    pub write: bool,
    pub write_expr: Option<Node<'v>>,
}

pub struct Var<'v> {
    pub defs: Vec<Def<'v>>,
    pub scope: Scope<'v>,
    pub references: Vec<Ref<'v>>,
}

pub struct Variables<'r, 'a, 's> {
    pub scopes: &'r Scopes<'a, 's>,
    pub tree: Tree,
    view: &'s View,
    vars: std::cell::RefCell<HashMap<VarKey, Rc<Var<'s>>>>,
    declared: OnceCell<HashMap<(Kind, u32), Vec<(String, VarKey)>>>,
    qualified: OnceCell<Vec<(Node<'s>, VarKey)>>,
}

impl<'r, 'a, 's> Variables<'r, 'a, 's> {
    pub fn new(scopes: &'r Scopes<'a, 's>, tree: Tree, view: &'s View) -> Variables<'r, 'a, 's> {
        Variables {
            scopes,
            tree,
            view,
            vars: Default::default(),
            declared: OnceCell::new(),
            qualified: OnceCell::new(),
        }
    }

    /// The plain function whose `arguments` a name means: the closest one around it that is not an arrow function.
    fn arguments_of(&self, identifier: Node<'s>) -> Option<VarKey> {
        let mut scope = self.tree.scope_of(identifier);
        loop {
            if scope.kind == Kind::Function && !scope.block.is("ArrowFunctionExpression") {
                return Some(VarKey::Arguments(scope.block.index));
            }
            scope = self.tree.upper(scope)?;
        }
    }

    /// `reference.resolved` for a name, when the name is a reference that resolves.
    pub fn resolve(&self, identifier: Node<'s>) -> Option<VarKey> {
        if skipped(identifier) {
            return None;
        }
        if let Some(symbol) = self.scopes.referenced(identifier) {
            return Some(VarKey::Symbol(symbol));
        }
        if let Some((_, key)) = self.qualified().iter().find(|(node, _)| *node == identifier) {
            return Some(*key);
        }
        let implicit = identifier.is("Identifier")
            && identifier.name().as_deref() == Some("arguments")
            && self.scopes.is_reference(identifier);
        if implicit { self.arguments_of(identifier) } else { None }
    }

    /// Whether the scope manager makes a reference of the identifier, resolved or not.
    pub fn is_reference(&self, identifier: Node<'s>) -> bool {
        let qualified = || self.qualified().iter().any(|(node, _)| *node == identifier);
        !skipped(identifier) && (self.scopes.is_reference(identifier) || qualified())
    }

    fn written(&self, identifier: Node<'s>, writes: Vec<Node<'s>>, found: &mut Vec<Ref<'s>>) {
        let from = self.tree.scope_of(identifier);
        if writes.is_empty() {
            found.push(Ref {
                identifier,
                from,
                write: true,
                write_expr: None,
            });
        }
        found.extend(writes.into_iter().map(|written| Ref {
            identifier,
            from,
            write: true,
            write_expr: Some(written),
        }));
    }

    fn build(&self, key: VarKey) -> Var<'s> {
        match key {
            VarKey::Symbol(symbol) => {
                let defs = self.scopes.defs(symbol);
                let names: Vec<u32> = defs.iter().map(|def| def.name.index).collect();
                let mut references = Vec::new();
                for reference in self.scopes.references(symbol) {
                    let identifier = reference.identifier;
                    if skipped(identifier)
                        || (names.contains(&identifier.index) && self.scopes.referenced(identifier) != Some(symbol))
                    {
                        continue;
                    }
                    if reference.write {
                        self.written(identifier, reference_writes(identifier), &mut references);
                    } else {
                        references.push(Ref {
                            identifier,
                            from: self.tree.scope_of(identifier),
                            write: false,
                            write_expr: None,
                        });
                    }
                }
                for (identifier, _) in self.qualified().iter().filter(|(_, found)| *found == key) {
                    references.push(Ref {
                        identifier: *identifier,
                        from: self.tree.scope_of(*identifier),
                        write: false,
                        write_expr: None,
                    });
                }
                for def in &defs {
                    let writes = binding_writes(def.name);
                    if !writes.is_empty() {
                        self.written(def.name, writes, &mut references);
                    }
                }
                references.sort_by_key(|reference| reference.identifier.start());
                let scope = defs.first().map_or(
                    Scope {
                        kind: Kind::Global,
                        block: self.view.program(),
                    },
                    |def| self.tree.of_definition(def),
                );
                Var {
                    defs,
                    scope,
                    references,
                }
            }
            VarKey::Arguments(function) => {
                let block = self.view.at(function);
                let named = self
                    .view
                    .nodes()
                    .filter(|node| node.is("Identifier") && node.name().as_deref() == Some("arguments"));
                let references = named
                    .filter(|identifier| {
                        self.scopes.referenced(*identifier).is_none()
                            && self.scopes.is_reference(*identifier)
                            && self.arguments_of(*identifier) == Some(key)
                    })
                    .map(|identifier| Ref {
                        identifier,
                        from: self.tree.scope_of(identifier),
                        write: false,
                        write_expr: None,
                    })
                    .collect();
                Var {
                    defs: Vec::new(),
                    scope: Scope {
                        kind: Kind::Function,
                        block,
                    },
                    references,
                }
            }
        }
    }

    pub fn var(&self, key: VarKey) -> Rc<Var<'s>> {
        if let Some(found) = self.vars.borrow().get(&key) {
            return found.clone();
        }
        let built = Rc::new(self.build(key));
        self.vars.borrow_mut().insert(key, built.clone());
        built
    }

    /// `scope.set`: the variables each scope declares, by name, in the order of their first definitions.
    fn declared(&self) -> &HashMap<(Kind, u32), Vec<(String, VarKey)>> {
        self.declared.get_or_init(|| {
            let mut found: HashMap<(Kind, u32), Vec<(u32, String, VarKey)>> = HashMap::new();
            for symbol in self.scopes.symbols() {
                let defs = self.scopes.defs(symbol);
                let Some(first) = defs.first() else { continue };
                let scope = self.tree.of_definition(first);
                found.entry(scope.key()).or_default().push((
                    first.name.start(),
                    self.scopes.name(symbol).to_string(),
                    VarKey::Symbol(symbol),
                ));
            }
            for function in self
                .view
                .nodes()
                .filter(|node| FUNCTIONS.contains(&node.kind()) && !node.is("ArrowFunctionExpression"))
            {
                found.entry((Kind::Function, function.index)).or_default().push((
                    0,
                    "arguments".to_string(),
                    VarKey::Arguments(function.index),
                ));
            }
            found
                .into_iter()
                .map(|(scope, mut names)| {
                    names.sort_by_key(|(start, _, _)| *start);
                    (scope, names.into_iter().map(|(_, name, key)| (name, key)).collect())
                })
                .collect()
        })
    }

    /// The leftmost names of qualified type names that oxc looks up as namespaces only, resolved as
    /// typescript-eslint resolves them: to the closest variable of that name, a class, interface or alias included.
    fn qualified(&self) -> &Vec<(Node<'s>, VarKey)> {
        self.qualified.get_or_init(|| {
            let lefts = self
                .view
                .nodes()
                .filter(|node| node.is("TSQualifiedName"))
                .filter_map(|node| node.node("left"));
            let unresolved = lefts.filter(|left| left.is("Identifier") && self.scopes.referenced(*left).is_none());
            unresolved.filter_map(|left| Some((left, self.lookup(left)?))).collect()
        })
    }

    fn lookup(&self, identifier: Node<'s>) -> Option<VarKey> {
        let name = identifier.name()?;
        let mut scope = Some(self.tree.scope_of(identifier));
        while let Some(current) = scope {
            if let Some(key) = self.in_scope(current, &name) {
                return Some(key);
            }
            scope = self.tree.upper(current);
        }
        None
    }

    /// `scope.set.get(name)`.
    pub fn in_scope(&self, scope: Scope<'s>, name: &str) -> Option<VarKey> {
        let names = self.declared().get(&scope.key())?;
        names.iter().find(|(declared, _)| declared == name).map(|(_, key)| *key)
    }

    /// Whether `inner` is `outer` or a scope inside it.
    pub fn within(&self, inner: Scope<'s>, outer: Scope<'s>) -> bool {
        let mut scope = Some(inner);
        while let Some(current) = scope {
            if current.key() == outer.key() {
                return true;
            }
            scope = self.tree.upper(current);
        }
        false
    }

    /// Whether `scope.through` holds a reference of the identifier: it is read inside the scope and resolves outside
    /// it, or nowhere.
    pub fn through(&self, scope: Scope<'s>, identifier: Node<'s>) -> bool {
        if !self.is_reference(identifier) || !self.within(self.tree.scope_of(identifier), scope) {
            return false;
        }
        self.resolve(identifier)
            .is_none_or(|key| !self.within(self.var(key).scope, scope))
    }
}

/// A name in the decorators of a parameter, which typescript-eslint's scope manager never visits.
fn skipped(identifier: Node) -> bool {
    identifier
        .ancestors()
        .filter(|node| node.is("Decorator"))
        .any(|decorator| {
            let Some(holder) = decorator.parent() else { return false };
            let function = holder
                .parent()
                .filter(|function| function.nodes("params").contains(&holder));
            holder.is("TSParameterProperty") || function.is_some()
        })
}
