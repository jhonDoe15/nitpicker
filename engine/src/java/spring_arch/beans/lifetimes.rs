//! `Lifetimes.singletons` and `Lifetimes.perUseBeans` for the request-state rule: the classes that live as one shared
//! instance (singleton components, servlet components, singleton `@Import`ed classes, singleton `@Bean` products
//! with the run's classes their method builds that are of the product's type, and the products' subclasses) and the
//! beans made per use. A class the method builds of another type (a per-request value its lambda makes) is not one.
use super::super::Classes;
use super::super::web::Code;
use super::super::world::listed_classes;
use super::{Lives, bean_methods, is_component, raw_return};
use crate::java::types::compiled::{CompiledClass, CompiledMethod};
use std::collections::{BTreeSet, HashMap};

const IMPORT: &str = "org.springframework.context.annotation.Import";
const SERVLET_COMPONENTS: [&str; 6] = [
    "jakarta.servlet.annotation.WebFilter",
    "jakarta.servlet.annotation.WebServlet",
    "jakarta.servlet.annotation.WebListener",
    "javax.servlet.annotation.WebFilter",
    "javax.servlet.annotation.WebServlet",
    "javax.servlet.annotation.WebListener",
];

/// The run's classes by the class they extend or implement.
pub fn children(classes: &Classes) -> HashMap<&str, Vec<&str>> {
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for (name, class) in &classes.main {
        for parent in class.superclass.iter().chain(&class.interfaces) {
            children.entry(parent.as_str()).or_default().push(name.as_str());
        }
    }
    children
}

/// ArchUnit's `getAllSubclasses`: the run's classes that extend or implement a class, directly or not.
pub fn subclasses<'c>(children: &HashMap<&str, Vec<&'c str>>, of: &str) -> BTreeSet<&'c str> {
    let mut found = BTreeSet::new();
    let mut pending = vec![of];
    while let Some(current) = pending.pop() {
        let direct = children.get(current).into_iter().flatten().copied();
        for child in direct.filter(|child| found.insert(*child)) {
            pending.push(child);
        }
    }
    found
}

pub fn singletons(classes: &Classes) -> BTreeSet<String> {
    let mut singletons = Singletons {
        classes,
        lives: Lives::new(classes),
        children: children(classes),
        code: None,
        found: BTreeSet::new(),
    };
    for (name, class) in &classes.main {
        let component = singletons.lives.of_component(class);
        if component.is_some_and(|scope| scope.is_singleton()) || is_servlet_component(class) {
            singletons.found.insert(name.clone());
        }
        singletons.add_imported(class);
        for method in bean_methods(classes, class) {
            if singletons.lives.of_product(&method.annotation_values).is_singleton() {
                singletons.add_product(name, method);
            }
        }
    }
    singletons.found
}

fn is_servlet_component(class: &CompiledClass) -> bool {
    class
        .annotations
        .iter()
        .any(|found| SERVLET_COMPONENTS.contains(&found.as_str()))
}

struct Singletons<'a> {
    classes: &'a Classes,
    lives: Lives<'a>,
    children: HashMap<&'a str, Vec<&'a str>>,
    code: Option<Code>,
    found: BTreeSet<String>,
}

impl Singletons<'_> {
    /// A class of the run that no component scan finds.
    fn plain(&self, name: &str) -> Option<&CompiledClass> {
        let class = self.classes.main.get(name);
        class.filter(|class| !is_component(self.classes, class))
    }

    fn add_imported(&mut self, class: &CompiledClass) {
        let imports = class.annotation_values.iter().filter(|found| found.name == IMPORT);
        for bean in imports.flat_map(listed_classes) {
            let imported = self.plain(bean);
            if imported.is_some_and(|found| self.lives.of_product(&found.annotation_values).is_singleton()) {
                self.found.insert(bean.clone());
            }
        }
    }

    /// The product of a singleton `@Bean` method, what the method builds of that type, and its subclasses.
    fn add_product(&mut self, owner: &str, method: &CompiledMethod) {
        let classes = self.classes;
        let made = raw_return(&method.descriptor);
        self.found.insert(made.clone());
        let key = (owner.to_string(), method.name.clone(), method.descriptor.clone());
        let code = self.code.get_or_insert_with(|| Code::read(classes));
        let calls = code
            .unit(&key)
            .map_or(&[][..], |unit| unit.constructor_calls.as_slice());
        let mut held: Vec<String> = calls
            .iter()
            .map(|call| &call.owner)
            .filter(|built| classes.assignable(built, &made))
            .cloned()
            .collect();
        if classes.main.contains_key(&made) {
            held.extend(subclasses(&self.children, &made).into_iter().map(str::to_string));
        }
        held.retain(|name| self.plain(name).is_some());
        self.found.extend(held);
    }
}

pub fn per_use_beans(classes: &Classes) -> BTreeSet<String> {
    let lives = Lives::new(classes);
    super::beans(classes, &lives)
        .into_iter()
        .filter(|bean| !bean.scope.is_singleton())
        .map(|bean| bean.kind)
        .collect()
}
