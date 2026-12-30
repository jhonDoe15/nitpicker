//! The `types` of the facts.
use crate::java::design_facts::ast::{FINAL, Flavor, Id, Kind, PRIVATE, PROTECTED, STATIC, SYNCHRONIZED, text};
use crate::java::design_facts::model::FieldRef;
use crate::java::design_facts::resolve::Project;
use serde_json::{Map, Value, json};

pub(super) fn annotated(project: &Project, annotations: &[Id], name: &str) -> bool {
    annotations
        .iter()
        .any(|annotation| super::annotation_name(&project.ast, *annotation) == name)
}

impl Project<'_> {
    pub(crate) fn is_final(&self, field: FieldRef) -> bool {
        let info = &self.types[field.owner];
        self.ast.variable(self.field_tree(field)).mods.has(FINAL)
            || info.flavor == Flavor::Record
            || info.lombok.final_fields
    }

    pub(super) fn is_private(&self, field: FieldRef) -> bool {
        let mods = &self.ast.variable(self.field_tree(field)).mods;
        mods.has(PRIVATE) || mods.has(PROTECTED) || self.types[field.owner].lombok.private_fields
    }

    pub(crate) fn defines_equality(&self, index: usize) -> bool {
        let info = &self.types[index];
        info.lombok.data
            || annotated(self, &self.ast.class(info.tree).mods.annotations, "EqualsAndHashCode")
            || info
                .methods
                .iter()
                .any(crate::java::design_facts::model::Method::is_equals)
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
                        matches!(
                            self.ast.kind(self.ast.unwrap(init)),
                            Kind::NewClass { .. } | Kind::Invoke { .. }
                        )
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
