//! The `initMethod` facts: which methods the container calls once on a bean. A bean is the object a `@Bean` method
//! returns, or a `new` it returns or assigns to the variable it returns. Objects it only passes on, such as arguments
//! of the returned constructor call, are not the bean.
use crate::java::context::lifecycle;
use crate::java::pmd::tree::ROOT;
use crate::java::pmd::xpath::eval::Machine;
use std::collections::BTreeSet;

const TYPES: &[&str] = &[
    "ClassDeclaration",
    "InterfaceDeclaration",
    "EnumDeclaration",
    "RecordDeclaration",
];
/// What a `return` returns from.
const OWN_RETURNS: &[&str] = &["MethodDeclaration", "LambdaExpression"];

impl Machine<'_, '_> {
    /// The `initMethod` names of the file's `@Bean` methods, each with the nested chains of the classes the bean may
    /// be (`Outer.Inner`, or a top-level `Name`), so that two nested classes with one simple name stay apart.
    pub(super) fn init_methods(&self) -> BTreeSet<(String, String)> {
        let mut names = BTreeSet::new();
        let declared = self.declared_chains();
        let beans = self
            .all_named("Annotation")
            .filter(|annotation| Self::class_name(self.node_type(*annotation)).as_deref() == Some(lifecycle::BEAN));
        for annotation in beans {
            let method = self.above(annotation).and_then(|list| self.above(list));
            let Some(method) = method.filter(|method| self.name(*method) == "MethodDeclaration") else {
                continue;
            };
            let owner = self.above(method).and_then(|body| self.above(body));
            let scope = owner.map_or_default(|owner| self.chain(owner));
            let classes = self.bean_classes(method, &scope, &declared);
            for init in self.named_inits(annotation) {
                names.extend(classes.iter().map(|class| (class.clone(), init.clone())));
            }
        }
        names
    }

    /// The chains of the classes declared outside any method.
    fn declared_chains(&self) -> Vec<String> {
        TYPES
            .iter()
            .flat_map(|kind| self.all_named(kind))
            .filter(|decl| !self.up(*decl).any(|around| self.name(around) == "Block"))
            .map(|decl| self.chain(decl))
            .collect()
    }

    /// The method names a `@Bean` annotation's `initMethod` is given.
    fn named_inits(&self, annotation: u32) -> Vec<String> {
        let pairs = self.below(annotation).filter(|node| {
            self.name(*node) == "MemberValuePair" && self.text_of(*node, "Name").as_deref() == Some("initMethod")
        });
        pairs
            .flat_map(|pair| self.below(pair))
            .filter(|node| self.name(*node) == "StringLiteral")
            .filter_map(|literal| self.text_of(literal, "ConstValue"))
            .map(|name| name.to_string())
            .collect()
    }

    /// The chain (`Outer.Inner`) of a class declaration, or `""` outside any class.
    pub(super) fn chain(&self, node: u32) -> String {
        let mut parts = Vec::new();
        let mut at = node;
        while at != ROOT {
            if TYPES.contains(&self.name(at))
                && let Some(name) = self.text_of(at, "SimpleName")
            {
                parts.push(name.to_string());
            }
            at = self.parent(at);
        }
        parts.reverse();
        parts.join(".")
    }

    /// The chains of the file's classes that a `@Bean` method's bean may be: its declared return type, and the class of
    /// each `new` it returns or assigns to the returned variable. A written name (`Name`, `Outer.Inner`) resolves to a
    /// top-level class, or to a class nested in the bean method's own class or in one around it, the innermost first.
    fn bean_classes(&self, method: u32, scope: &str, declared: &[String]) -> Vec<String> {
        let returned = self.kids_named(method, "ClassType").into_iter();
        let mut written: Vec<String> = returned.filter_map(|kind| self.written_name(kind)).collect();
        let news = self.returned_news(method).into_iter();
        let kinds = news.filter_map(|call| self.kids_named(call, "ClassType").first().copied());
        written.extend(kinds.filter_map(|kind| self.written_name(kind)));
        written
            .iter()
            .filter_map(|name| resolved(name, scope, declared))
            .collect()
    }

    /// A class name as the source writes it, with the outer classes before it (`Outer.Inner`). `None` for a class of
    /// another package.
    fn written_name(&self, kind: u32) -> Option<String> {
        let package = self
            .text_of(kind, "PackageQualifier")
            .filter(|package| !package.is_empty());
        if package.is_some_and(|package| !self.is_own_package(&package)) {
            return None;
        }
        let name = self.text_of(kind, "SimpleName")?;
        match self.kids_named(kind, "ClassType").first() {
            Some(outer) => Some(format!("{}.{name}", self.written_name(*outer)?)),
            None => Some(name.to_string()),
        }
    }

    fn is_own_package(&self, name: &str) -> bool {
        let declarations = self.tree.named.get("PackageDeclaration").into_iter().flatten();
        declarations
            .copied()
            .any(|declaration| self.text_of(declaration, "Name").as_deref() == Some(name))
    }

    /// The `new` expressions a method returns directly, or returns through the local variables it assigns them to. A
    /// `return` of a lambda or class inside the method is not the method's own.
    fn returned_news(&self, method: u32) -> Vec<u32> {
        let mut calls = Vec::new();
        let mut followed = BTreeSet::new();
        for ret in self.below(method).filter(|node| self.name(*node) == "ReturnStatement") {
            if self.up(ret).find(|node| OWN_RETURNS.contains(&self.name(*node))) != Some(method) {
                continue;
            }
            for expr in &self.tree.nodes[ret as usize].children {
                self.returned_expr(method, *expr, &mut followed, &mut calls);
            }
        }
        calls
    }

    /// Adds the `new` an expression yields: through a cast, as either branch of a conditional, or through a variable.
    /// Each assigned expression is `followed` once.
    fn returned_expr(&self, method: u32, expr: u32, followed: &mut BTreeSet<u32>, calls: &mut Vec<u32>) {
        if !followed.insert(expr) {
            return;
        }
        let kids = &self.tree.nodes[expr as usize].children;
        let yielded = match self.name(expr) {
            "ConstructorCall" => {
                calls.push(expr);
                Vec::new()
            }
            "CastExpression" => kids.last().copied().into_iter().collect(),
            "ConditionalExpression" => kids.iter().skip(1).copied().collect(),
            "VariableAccess" => self.values_of(method, expr),
            _ => Vec::new(),
        };
        for inner in yielded {
            self.returned_expr(method, inner, followed, calls);
        }
    }

    /// The expressions a variable may hold where `access` reads it: those assigned before it, back to the last one
    /// that a statement of a block around the read assigns in any case.
    fn values_of(&self, method: u32, access: u32) -> Vec<u32> {
        let Some(var) = self.text_of(access, "Name") else {
            return Vec::new();
        };
        let declared = self.declarator_of(method, access, &var);
        let mut values = Vec::new();
        for node in (method + 1..access)
            .rev()
            .filter(|node| self.tree.last[*node as usize] < access)
        {
            let kids = &self.tree.nodes[node as usize].children;
            let assigns = match self.name(node) {
                "VariableDeclarator" => Some(node) == declared,
                "AssignmentExpression" => kids.first().is_some_and(|left| {
                    let named =
                        self.name(*left) == "VariableAccess" && self.text_of(*left, "Name").as_ref() == Some(&var);
                    named && self.declarator_of(method, *left, &var) == declared
                }),
                _ => false,
            };
            if assigns {
                values.extend(kids.get(1).copied());
                let block = self.parent(self.parent(node));
                if self.name(block) == "Block" && self.tree.last[block as usize] >= access {
                    break;
                }
            }
        }
        values
    }

    /// The declarator of the local variable a name means at `access`: the last one before it whose block is around it.
    fn declarator_of(&self, method: u32, access: u32, var: &str) -> Option<u32> {
        (method + 1..access).rev().find(|node| {
            let id = self.tree.nodes[*node as usize].children.first().copied();
            self.name(*node) == "VariableDeclarator"
                && id.is_some_and(|id| self.text_of(id, "Name").as_deref() == Some(var))
                && self.tree.last[self.parent(self.parent(*node)) as usize] >= access
        })
    }

    fn up(&self, node: u32) -> impl Iterator<Item = u32> + '_ {
        std::iter::successors(self.above(node), move |at| self.above(*at))
    }
}

/// The chain a written class name means inside `scope`: the class of the innermost enclosing class that has it, or the
/// top-level one.
fn resolved(name: &str, scope: &str, declared: &[String]) -> Option<String> {
    let mut around = Some(scope).filter(|scope| !scope.is_empty());
    while let Some(outer) = around {
        let nested = format!("{outer}.{name}");
        if declared.contains(&nested) {
            return Some(nested);
        }
        around = outer.rsplit_once('.').map(|(outer, _)| outer);
    }
    declared.iter().find(|chain| *chain == name).cloned()
}
