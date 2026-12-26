//! The moments a method, constructor or initializer has by itself, from what it is and how it is annotated.
use super::Unit;
use crate::java::context::Moment;
use crate::java::context::lifecycle::{self, Declared};
use crate::java::pmd::tree::Value;
use crate::java::pmd::xpath::eval::Machine;
use std::collections::BTreeSet;

impl Machine<'_, '_> {
    pub fn own_unit(&self, id: u32, bound: &BTreeSet<(String, String)>) -> Unit {
        match self.name(id) {
            "MethodDeclaration" => Unit {
                moments: self.method_moments(id, bound).unwrap_or_default(),
                ..Unit::default()
            },
            "Initializer" | "FieldDeclaration" if self.flag_of(id, "Static") => Unit {
                class_init: true,
                ..Unit::default()
            },
            _ => Unit {
                moments: [Moment::Init, Moment::Construction].into(),
                per_instance: true,
                class_init: false,
            },
        }
    }

    fn method_moments(&self, id: u32, bound: &BTreeSet<(String, String)>) -> Option<BTreeSet<Moment>> {
        let owner = self.owner_of(self.parent(id))?;
        let annotations = self.annotations_on(id);
        let name = self.text_of(id, "Name").unwrap_or_default();
        let declared = Declared {
            name: &name,
            parameters: match self.tree.attribute(self.file, id, "Arity") {
                Some(Value::Whole(arity)) => arity as usize,
                _ => 0,
            },
            is_static: self.flag_of(id, "Static"),
            annotations: &annotations,
            events: &self.event_types(id, &annotations),
        };
        let is_a = |kind: &str| self.node_type_is(owner, kind, false);
        let mut moments: BTreeSet<Moment> = lifecycle::moments_of(&declared, &is_a).into_iter().collect();
        if declared.parameters == 0 && bound.contains(&(self.chain(owner), name.to_string())) {
            moments.extend([Moment::Init, Moment::PostConstruct]);
        }
        if self.binds(owner, &declared) {
            moments.insert(Moment::Init);
        }
        Some(moments)
    }

    fn event_types(&self, method: u32, annotations: &[Vec<String>]) -> Vec<String> {
        let mut written = annotations.iter().filter_map(|carried| carried.first());
        if !written.any(|name| name == lifecycle::EVENT_LISTENER) {
            return Vec::new();
        }
        let listed = self.listed_events(method);
        if !listed.is_empty() {
            return listed;
        }
        self.kids_named(method, "FormalParameters")
            .into_iter()
            .flat_map(|parameters| self.kids_named(parameters, "FormalParameter"))
            .filter_map(|parameter| Self::class_name(self.node_type(parameter)))
            .collect()
    }

    /// The event classes a method's annotations name.
    fn listed_events(&self, method: u32) -> Vec<String> {
        self.declared_annotations(method)
            .into_iter()
            .flat_map(|annotation| self.below(annotation))
            .filter(|node| self.name(*node) == "ClassLiteral")
            .filter_map(|literal| self.tree.nodes[literal as usize].children.first().copied())
            .filter_map(|kind| Self::class_name(self.node_type(kind)))
            .collect()
    }

    /// A setter of a class the container binds from configuration (`@ConfigurationProperties`).
    fn binds(&self, owner: u32, method: &Declared) -> bool {
        let sets = method.name.len() > 3 && method.name.starts_with("set");
        let bound = |name: &String| lifecycle::BOUND_PROPERTIES.contains(&name.as_str());
        !method.is_static && method.parameters == 1 && sets && self.annotations_on(owner).iter().flatten().any(bound)
    }
}
