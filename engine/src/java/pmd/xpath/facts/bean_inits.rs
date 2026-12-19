//! The `initMethod` facts: which methods the container calls once on a bean. A bean is the object a `@Bean` method
//! returns, or a `new` it returns or assigns to the variable it returns. Objects it only passes on, such as arguments
//! of the returned constructor call, are not the bean.
use super::super::eval::Machine;
use crate::java::context::lifecycle;
use crate::java::pmd::tree::{Value, ROOT};
use std::collections::BTreeSet;

const TYPES: &[&str] = &["ClassDeclaration", "InterfaceDeclaration", "EnumDeclaration", "RecordDeclaration"];

impl<'a, 't> Machine<'a, 't> {
    /// The `initMethod` names of the file's `@Bean` methods, each with the nested chains of the classes the bean may
    /// be (`Outer.Inner`, or a top-level `Name`), so that two nested classes with one simple name stay apart.
    pub(super) fn init_methods(&self) -> BTreeSet<(String, String)> {
        let mut names = BTreeSet::new();
        let declared: Vec<(String, String)> = TYPES
            .iter()
            .flat_map(|kind| self.tree.named.get(kind).into_iter().flatten().copied())
            .filter_map(|decl| Some((self.text_of(decl, "SimpleName")?.to_string(), self.chain(decl))))
            .collect();
        for annotation in self.tree.named.get("Annotation").into_iter().flatten().copied() {
            if self.class_name(self.node_type(annotation)).as_deref() != Some(lifecycle::BEAN) {
                continue;
            }
            let list = self.parent(annotation);
            let method = if list == ROOT { ROOT } else { self.parent(list) };
            if method == ROOT || self.name(method) != "MethodDeclaration" {
                continue;
            }
            let body = self.parent(method);
            let owner = if body == ROOT { ROOT } else { self.parent(body) };
            let scope = self.chain(owner);
            let classes = self.bean_classes(method, &scope, &declared);
            for pair in self.below(annotation).filter(|node| self.name(*node) == "MemberValuePair") {
                if self.text_of(pair, "Name").as_deref() != Some("initMethod") {
                    continue;
                }
                for node in self.below(pair) {
                    let literal = self.tree.attribute(self.file, node, "ConstValue");
                    if let (Some(Value::Text(text)), "StringLiteral") = (literal, self.name(node)) {
                        names.extend(classes.iter().map(|class| (class.clone(), text.to_string())));
                    }
                }
            }
        }
        names
    }

    /// The chain (`Outer.Inner`) of a class declaration, or `""` outside any class.
    pub(super) fn chain(&self, node: u32) -> String {
        let mut parts = Vec::new();
        let mut at = node;
        while at != ROOT {
            if TYPES.contains(&self.name(at)) {
                if let Some(name) = self.text_of(at, "SimpleName") {
                    parts.push(name.to_string());
                }
            }
            at = self.parent(at);
        }
        parts.reverse();
        parts.join(".")
    }

    /// The chains of the file's classes that a `@Bean` method's bean may be: its declared return type, and the class of
    /// each `new` it returns or assigns to the returned variable. A simple name resolves to a top-level class or to a
    /// class nested in the bean method's own class.
    fn bean_classes(&self, method: u32, scope: &str, declared: &[(String, String)]) -> Vec<String> {
        let returned = self.kids_named(method, "ClassType").into_iter();
        let mut simples: Vec<String> = returned.filter_map(|kind| self.simple_of(kind)).collect();
        let news = self.returned_news(method).into_iter();
        let kinds = news.filter_map(|call| self.kids_named(call, "ClassType").first().copied());
        simples.extend(kinds.filter_map(|kind| self.simple_of(kind)));
        let mut chains = Vec::new();
        for simple in simples {
            for (name, chain) in declared {
                let nested = if scope.is_empty() { chain.clone() } else { format!("{scope}.{simple}") };
                if *name == simple && (*chain == simple || *chain == nested) {
                    chains.push(chain.clone());
                }
            }
        }
        chains
    }

    fn simple_of(&self, kind: u32) -> Option<String> {
        self.text_of(kind, "SimpleName").map(|name| name.to_string())
    }

    /// The `new` expressions a method returns directly, or returns through a variable it assigns them to.
    fn returned_news(&self, method: u32) -> Vec<u32> {
        let mut calls = Vec::new();
        for ret in self.below(method).filter(|node| self.name(*node) == "ReturnStatement").collect::<Vec<_>>() {
            for expr in self.tree.nodes[ret as usize].children.clone() {
                self.returned_expr(method, expr, &mut calls);
            }
        }
        calls
    }

    /// Adds the `new` an expression yields: through a cast, or as either branch of a conditional.
    fn returned_expr(&self, method: u32, expr: u32, calls: &mut Vec<u32>) {
        let kids = self.tree.nodes[expr as usize].children.clone();
        match self.name(expr) {
            "ConstructorCall" => calls.push(expr),
            "CastExpression" => kids.last().into_iter().for_each(|inner| self.returned_expr(method, *inner, calls)),
            "ConditionalExpression" => {
                for branch in kids.iter().skip(1) {
                    self.returned_expr(method, *branch, calls);
                }
            }
            "VariableAccess" => {
                if let Some(var) = self.text_of(expr, "Name") {
                    calls.extend(self.news_assigned_to(method, &var));
                }
            }
            _ => {}
        }
    }

    fn news_assigned_to(&self, method: u32, var: &str) -> Vec<u32> {
        self.below(method)
            .filter_map(|node| match self.name(node) {
                "VariableDeclarator" => {
                    let id = self.kids_named(node, "VariableId").first().copied()?;
                    let init = *self.tree.nodes[node as usize].children.get(1)?;
                    let same = self.text_of(id, "Name").as_deref() == Some(var);
                    (same && self.name(init) == "ConstructorCall").then_some(init)
                }
                "AssignmentExpression" => {
                    let kids = &self.tree.nodes[node as usize].children;
                    let (left, right) = (*kids.first()?, *kids.get(1)?);
                    let named = self.name(left) == "VariableAccess";
                    let named = named && self.text_of(left, "Name").as_deref() == Some(var);
                    (named && self.name(right) == "ConstructorCall").then_some(right)
                }
                _ => None,
            })
            .collect()
    }
}
