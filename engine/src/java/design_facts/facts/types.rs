//! `facts/TypeFacts.java` and `facts/Mutability.java`: the `types` of the facts.
use crate::java::design_facts::ast::{FINAL, Flavor, Id, Kind, PRIVATE, PROTECTED, STATIC, SYNCHRONIZED, text};
use crate::java::design_facts::model::FieldRef;
use crate::java::design_facts::resolve::{Project, Site};
use serde_json::{Map, Value, json};

/// The collection and buffer classes whose `new` makes a fresh, mutable object.
pub(crate) const CREATED: &[&str] = &[
    "ArrayList", "LinkedList", "HashMap", "LinkedHashMap", "TreeMap", "HashSet", "LinkedHashSet", "TreeSet",
    "ArrayDeque", "PriorityQueue", "Stack", "Vector", "Hashtable", "IdentityHashMap", "WeakHashMap", "EnumMap",
    "ConcurrentHashMap", "ConcurrentLinkedQueue", "ConcurrentLinkedDeque", "CopyOnWriteArrayList",
    "CopyOnWriteArraySet", "ConcurrentSkipListMap", "ConcurrentSkipListSet", "LinkedBlockingQueue",
    "ArrayBlockingQueue", "LinkedBlockingDeque", "StringBuilder", "StringBuffer", "BitSet", "Properties",
];

fn annotated(project: &Project, annotations: &[Id], name: &str) -> bool {
    annotations.iter().any(|annotation| super::annotation_name(&project.ast, *annotation) == name)
}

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
                let declares = class.members.iter().any(|member| {
                    matches!(ast.kind(*member), Kind::Variable(variable) if variable.name == self.name)
                });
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
    pub(crate) fn is_final(&self, field: FieldRef) -> bool {
        let info = &self.types[field.owner];
        self.ast.variable(self.field_tree(field)).mods.has(FINAL)
            || info.flavor == Flavor::Record
            || info.lombok.final_fields
    }

    fn is_private(&self, field: FieldRef) -> bool {
        let mods = &self.ast.variable(self.field_tree(field)).mods;
        mods.has(PRIVATE) || mods.has(PROTECTED) || self.types[field.owner].lombok.private_fields
    }

    pub(crate) fn defines_equality(&self, index: usize) -> bool {
        let info = &self.types[index];
        info.lombok.data
            || annotated(self, &self.ast.class(info.tree).mods.annotations, "EqualsAndHashCode")
            || info.methods.iter().any(crate::java::design_facts::model::Method::is_equals)
    }

    /// A private or final field that is only ever given fresh collections or arrays.
    fn is_mutable(&self, field: FieldRef) -> bool {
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
                let site = Site { owner: Some(owner), unit: self.types[owner].unit, type_vars: None };
                let name = text::type_text(&self.ast, *ty);
                let simple = name.rsplit('.').next().unwrap_or("");
                self.resolve_tree(Some(*ty), site).is_none() && CREATED.contains(&simple)
            }
            _ => false,
        }
    }

    fn field_facts(&self, index: usize) -> Vec<Value> {
        let mut facts = Vec::new();
        for at in 0..self.types[index].fields.len() {
            let field = FieldRef { owner: index, at };
            if self.types[index].fields[at].is_static {
                continue;
            }
            let mut entry = Map::new();
            entry.insert("name".to_string(), json!(self.field_name(field)));
            if self.is_mutable(field) {
                entry.insert("mutable".to_string(), json!(true));
            }
            if self.is_private(field) {
                entry.insert("private".to_string(), json!(true));
            }
            facts.push(Value::Object(entry));
        }
        facts
    }

    pub(crate) fn type_facts(&self, index: usize) -> Value {
        let info = &self.types[index];
        let fields = self.field_facts(index);
        self.link(index);
        let mut supertypes: Vec<&str> = Vec::new();
        for parent in info.supers.borrow().iter() {
            let id = self.types[*parent].id.as_str();
            if !supertypes.contains(&id) {
                supertypes.push(id);
            }
        }
        let mut facts = Map::new();
        facts.insert("id".to_string(), json!(info.id));
        facts.insert("file".to_string(), json!(self.units[info.unit].file));
        facts.insert("name".to_string(), json!(info.simple));
        facts.insert("line".to_string(), json!(self.ast.at(info.tree).line));
        facts.insert("kind".to_string(), json!(info.design_kind));
        facts.insert("exported".to_string(), json!(self.type_exported(index)));
        facts.insert("fields".to_string(), Value::Array(fields));
        if !supertypes.is_empty() {
            facts.insert("supertypes".to_string(), json!(supertypes));
        }
        if info.design_kind == "class" && self.adds(info.tree) {
            facts.insert("adorned".to_string(), json!(true));
        }
        if info.flavor == Flavor::Enum {
            facts.insert("cases".to_string(), json!(info.cases));
        }
        Value::Object(facts)
    }

    /// Whether a class holds more than data: a supertype, a framework annotation or work of its own.
    fn adds(&self, tree: Id) -> bool {
        let class = self.ast.class(tree);
        class.extends.is_some()
            || !class.implements.is_empty()
            || self.wired(class.mods.flags, &class.mods.annotations)
            || class.members.iter().any(|member| self.member_adds(*member))
    }

    fn wired(&self, flags: u8, annotations: &[Id]) -> bool {
        flags & SYNCHRONIZED != 0
            || annotations.iter().any(|annotation| {
                matches!(self.ast.kind(*annotation), Kind::Annotation(name, _)
                    if !text::source_text(&self.ast, *name).ends_with("Override"))
            })
    }

    fn member_adds(&self, member: Id) -> bool {
        match self.ast.kind(member) {
            Kind::Variable(field) => {
                self.wired(field.mods.flags, &field.mods.annotations)
                    || field.mods.has(STATIC)
                    || field.init.is_some_and(|init| {
                        matches!(self.ast.kind(self.ast.unwrap(init)), Kind::NewClass { .. } | Kind::Invoke { .. })
                    })
            }
            Kind::Method(method) => {
                self.wired(method.mods.flags, &method.mods.annotations)
                    || method.params.iter().any(|param| {
                        let mods = &self.ast.variable(*param).mods;
                        self.wired(mods.flags, &mods.annotations)
                    })
                    || (method.name == "<init>" && !self.assigns_only(method.body))
            }
            Kind::Block(_) => true,
            _ => false,
        }
    }

    fn assigns_only(&self, body: Option<Id>) -> bool {
        let Some(Kind::Block(statements)) = body.map(|body| self.ast.kind(body)) else {
            return true;
        };
        statements.iter().all(|statement| {
            let Kind::Statement(expression) = self.ast.kind(*statement) else {
                return false;
            };
            match self.ast.kind(*expression) {
                Kind::Invoke { select, arguments, .. } => {
                    arguments.is_empty() && text::type_text(&self.ast, *select) == "super"
                }
                Kind::Assign(_, value) => matches!(self.ast.kind(*value), Kind::Identifier(_)),
                _ => false,
            }
        })
    }
}
