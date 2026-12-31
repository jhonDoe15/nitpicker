//! Whether a field is only ever given fresh collections or arrays.
use super::types::annotated;
use crate::java::design_facts::ast::{Id, Kind, text};
use crate::java::design_facts::model::FieldRef;
use crate::java::design_facts::resolve::{Project, Site};

/// The collection and buffer classes whose `new` makes a fresh, mutable object.
pub(crate) const CREATED: &[&str] = &[
    "ArrayList",
    "LinkedList",
    "HashMap",
    "LinkedHashMap",
    "TreeMap",
    "HashSet",
    "LinkedHashSet",
    "TreeSet",
    "ArrayDeque",
    "PriorityQueue",
    "Stack",
    "Vector",
    "Hashtable",
    "IdentityHashMap",
    "WeakHashMap",
    "EnumMap",
    "ConcurrentHashMap",
    "ConcurrentLinkedQueue",
    "ConcurrentLinkedDeque",
    "CopyOnWriteArrayList",
    "CopyOnWriteArraySet",
    "ConcurrentSkipListMap",
    "ConcurrentSkipListSet",
    "LinkedBlockingQueue",
    "ArrayBlockingQueue",
    "LinkedBlockingDeque",
    "StringBuilder",
    "StringBuffer",
    "BitSet",
    "Properties",
];

/// The values given to the field `name` anywhere in the outermost type that holds it. A nested class that declares a
/// field of that name, and a method that declares a variable of it, hide it; `this.x` counts only directly inside the
/// field's type. A compound assignment is collected as the assignment itself, which is never a fresh value.
struct Assignments<'a, 'p> {
    project: &'a Project<'p>,
    name: &'a str,
    owner: Id,
    assigned: Vec<Id>,
    classes: Vec<Id>,
    shadowed: Vec<bool>,
}

impl Assignments<'_, '_> {
    fn hidden(&self) -> bool {
        self.shadowed.last().copied().unwrap_or(false)
    }

    fn scan(&mut self, node: Id) {
        let ast = &self.project.ast;
        match ast.kind(node) {
            Kind::Class(class) => {
                let owner = node == self.owner;
                let declares = class
                    .members
                    .iter()
                    .any(|member| matches!(ast.kind(*member), Kind::Variable(variable) if variable.name == self.name));
                let hidden = !owner && (declares || self.hidden());
                self.classes.push(node);
                self.shadowed.push(hidden);
                self.descend(node);
                self.shadowed.pop();
                self.classes.pop();
                return;
            }
            Kind::Method(_) => {
                let hidden = self.hidden() || self.declares_local(node);
                self.shadowed.push(hidden);
                self.descend(node);
                self.shadowed.pop();
                return;
            }
            Kind::Assign(variable, value) => {
                if self.names(*variable) {
                    self.assigned.push(*value);
                }
            }
            Kind::Compound(variable, _) => {
                if self.names(*variable) {
                    self.assigned.push(node);
                }
            }
            _ => {}
        }
        self.descend(node);
    }

    fn descend(&mut self, node: Id) {
        for child in self.project.ast.child_list(node) {
            self.scan(child);
        }
    }

    /// A variable of the name anywhere in a method, not looking into the classes inside it.
    fn declares_local(&self, node: Id) -> bool {
        let ast = &self.project.ast;
        match ast.kind(node) {
            Kind::Class(_) => false,
            Kind::Variable(variable) if variable.name == self.name => true,
            _ => ast.child_list(node).into_iter().any(|child| self.declares_local(child)),
        }
    }

    /// Whether the assigned variable is the field.
    fn names(&self, variable: Id) -> bool {
        let ast = &self.project.ast;
        match ast.kind(ast.unparen(variable)) {
            Kind::Identifier(name) => name == self.name && !self.hidden(),
            Kind::Select(object, name) => {
                name == self.name
                    && text::is_this(ast, ast.unparen(*object))
                    && self.classes.last() == Some(&self.owner)
            }
            _ => false,
        }
    }
}

impl Project<'_> {
    /// A private or final field that is only ever given fresh collections or arrays.
    pub(super) fn is_mutable(&self, field: FieldRef) -> bool {
        let variable = self.ast.variable(self.field_tree(field));
        let is_final = self.is_final(field);
        let annotations = &variable.mods.annotations;
        let replaceable = self.types[field.owner].lombok.replaceable
            || annotated(self, annotations, "Setter")
            || annotated(self, annotations, "With");
        if !is_final && (!self.is_private(field) || replaceable) {
            return false;
        }
        let mut top = field.owner;
        while let Some(outer) = self.types[top].outer {
            top = outer;
        }
        let mut scan = Assignments {
            project: self,
            name: &variable.name,
            owner: self.types[field.owner].tree,
            assigned: variable.init.into_iter().collect(),
            classes: Vec::new(),
            shadowed: vec![false],
        };
        scan.scan(self.types[top].tree);
        !scan.assigned.is_empty() && scan.assigned.iter().all(|value| self.fresh(*value, field.owner))
    }

    /// An array, or `new T(...)` of a collection or buffer class from outside the sources.
    fn fresh(&self, value: Id, owner: usize) -> bool {
        match self.ast.kind(self.ast.unparen(value)) {
            Kind::NewArray(_) => true,
            Kind::NewClass { ty, body: None, .. } => {
                let site = Site {
                    owner: Some(owner),
                    unit: self.types[owner].unit,
                    type_vars: None,
                };
                let name = text::type_text(&self.ast, *ty);
                let simple = name.rsplit('.').next().unwrap_or("");
                self.resolve_tree(Some(*ty), site).is_none() && CREATED.contains(&simple)
            }
            _ => false,
        }
    }
}
