//! `jpa/Entities.java`: the lazy relations, identifiers, named entity graphs and named queries of the JPA entities
//! and mapped superclasses among the project classes.
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::descriptor;
use crate::java::effects::classes::annotations::{self, Annotated, find};
use crate::java::effects::classes::index::ClassIndex;
use crate::java::effects::jdk;
use std::collections::HashMap;

/// `Entities.Relation`.
#[derive(Debug, Clone, PartialEq)]
pub struct Relation {
    pub entity: String,
    pub name: String,
    pub target: Option<String>,
    pub collection: bool,
    pub batched: bool,
}

const NAMESPACES: &[&str] = &["Ljakarta/persistence/", "Ljavax/persistence/"];
const TO_MANY: &[&str] = &["OneToMany", "ManyToMany"];
const TO_ONE: &[&str] = &["ManyToOne", "OneToOne"];
const BATCH_SIZE: &str = "Lorg/hibernate/annotations/BatchSize;";
const FETCH: &str = "Lorg/hibernate/annotations/Fetch;";

pub struct Entities<'a> {
    index: &'a ClassIndex,
    default_batch: bool,
    relations: HashMap<String, HashMap<String, Relation>>,
    identifiers: HashMap<String, Vec<String>>,
    graphs: HashMap<String, Vec<String>>,
    named_queries: HashMap<String, String>,
}

/// `Entities.jpa`: the annotation `<namespace><simple>;` of the first namespace that has it.
fn jpa<'a>(simple: &str, visible: &'a [Annotation], invisible: &'a [Annotation]) -> Option<&'a Annotation> {
    NAMESPACES
        .iter()
        .find_map(|namespace| find(&format!("{namespace}{simple};"), visible, invisible))
}

/// Java's `Character.toUpperCase` or `toLowerCase` of the first character, the rest kept.
fn first_changed(text: &str, upper: bool) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let changed = if upper { jdk::upper(first) } else { jdk::lower(first) };
    std::iter::once(changed).chain(chars).collect()
}

fn getter(field: &str) -> String {
    if field.is_empty() {
        String::new()
    } else {
        format!("get{}", first_changed(field, true))
    }
}

/// The internal name of a class type descriptor; `None` for primitives and arrays.
fn object(desc: &str) -> Option<String> {
    desc.strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .map(String::from)
}

/// `Entities.elementType`: the class of the last type argument of a generic signature.
pub fn element_type(signature: Option<&str>) -> Option<String> {
    let signature = signature?;
    let (open, close) = (signature.find('<')?, signature.rfind('>')?);
    let arguments = signature.get(open + 1..close)?;
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (position, current) in arguments.char_indices() {
        depth += match current {
            '<' => 1,
            '>' => -1,
            _ => 0,
        };
        if current == ';' && depth == 0 {
            parts.push(&arguments[start..=position]);
            start = position + 1;
        }
    }
    let last = parts.last()?;
    let last = last.strip_prefix(['+', '-']).unwrap_or(last);
    let rest = last.strip_prefix('L')?;
    let end = rest.find('<').or_else(|| rest.find(';'))?;
    Some(rest[..end].to_string())
}

impl<'a> Entities<'a> {
    pub fn new(index: &'a ClassIndex, default_batch: bool) -> Entities<'a> {
        let mut entities = Entities {
            index,
            default_batch,
            relations: HashMap::new(),
            identifiers: HashMap::new(),
            graphs: HashMap::new(),
            named_queries: HashMap::new(),
        };
        for node in index.project_classes() {
            let class = &node.class;
            let persistent = ["Entity", "MappedSuperclass"]
                .iter()
                .any(|simple| jpa(simple, class.visible(), class.invisible()).is_some());
            if persistent {
                entities.read(class);
            }
        }
        entities
    }

    /// Whether any entity of the view has a lazy relation.
    pub fn any_relation(&self) -> bool {
        self.relations.values().any(|known| !known.is_empty())
    }

    pub fn relation(&self, owner: &str, getter: &str, desc: &str) -> Option<&Relation> {
        if descriptor::argument_count(desc) > 0 {
            return None;
        }
        self.lineage(owner)
            .iter()
            .find_map(|kind| self.relations.get(kind).and_then(|known| known.get(getter)))
    }

    pub fn identifier(&self, owner: &str, getter: &str) -> bool {
        let has = |kind: &String| {
            self.identifiers
                .get(kind)
                .is_some_and(|known| known.iter().any(|it| it == getter))
        };
        self.lineage(owner).iter().any(has)
    }

    pub fn graph(&self, name: &str) -> &[String] {
        self.graphs.get(name).map_or(&[], Vec::as_slice)
    }

    pub fn named_query(&self, name: &str) -> Option<&str> {
        self.named_queries.get(name).map(String::as_str)
    }

    fn lineage(&self, owner: &str) -> Vec<String> {
        let ancestors = self.index.ancestors(owner);
        std::iter::once(owner.to_string())
            .chain(ancestors.order.iter().map(|name| name.to_string()))
            .collect()
    }

    fn read(&mut self, class: &crate::java::bytecode::class::ClassFile) {
        let name = &*class.name;
        let simple = &name[name.rfind('/').map_or(0, |slash| slash + 1)..];
        for field in &class.fields {
            let (getter, desc) = (getter(&field.name), object(&field.desc));
            self.member(
                name,
                &getter,
                &field.name,
                desc,
                field.signature.as_deref(),
                (field.visible(), field.invisible()),
            );
        }
        for method in &class.methods {
            if method.name.starts_with("get") && method.name.chars().count() > 3 {
                let property = first_changed(&method.name[3..], false);
                let desc = object(descriptor::returns(&method.desc));
                let annotations = (method.visible(), method.invisible());
                self.member(
                    name,
                    &method.name,
                    &property,
                    desc,
                    method.signature.as_deref(),
                    annotations,
                );
            }
        }
        for annotation in class.annotations() {
            self.class_annotation(annotation, simple);
        }
    }

    fn member(
        &mut self,
        owner: &str,
        getter: &str,
        property: &str,
        desc: Option<String>,
        signature: Option<&str>,
        (visible, invisible): (&[Annotation], &[Annotation]),
    ) {
        if jpa("Id", visible, invisible).is_some() || jpa("EmbeddedId", visible, invisible).is_some() {
            let known = self.identifiers.entry(owner.to_string()).or_default();
            if !known.iter().any(|it| it == getter) {
                known.push(getter.to_string());
            }
        }
        for kind in TO_MANY.iter().chain(TO_ONE) {
            let Some(mapping) = jpa(kind, visible, invisible) else {
                continue;
            };
            let collection = TO_MANY.contains(kind);
            let fetch = annotations::enum_value(Some(mapping), "fetch");
            let lazy = if collection {
                fetch != Some("EAGER")
            } else {
                fetch == Some("LAZY")
            };
            if !lazy {
                return;
            }
            let declared = annotations::strings(Some(mapping), "targetEntity");
            let target = match declared.first() {
                Some(first) if first != "void" => Some(first.clone()),
                _ if collection => element_type(signature),
                _ => desc,
            };
            let fetch_mode = find(FETCH, visible, invisible);
            let batched = self.default_batch
                || find(BATCH_SIZE, visible, invisible).is_some()
                || annotations::enum_value(fetch_mode, "value") == Some("SUBSELECT")
                || target
                    .as_deref()
                    .is_some_and(|target| self.index.annotated(target, BATCH_SIZE));
            let relation = Relation {
                entity: owner.to_string(),
                name: property.to_string(),
                target,
                collection,
                batched,
            };
            self.relations
                .entry(owner.to_string())
                .or_default()
                .insert(getter.to_string(), relation);
            return;
        }
    }

    fn class_annotation(&mut self, annotation: &Annotation, simple: &str) {
        for namespace in NAMESPACES {
            let desc = &*annotation.desc;
            if desc == format!("{namespace}NamedEntityGraph;") {
                self.add_graph(annotation, simple);
            } else if desc == format!("{namespace}NamedQuery;") {
                self.named(annotation);
            } else if desc == format!("{namespace}NamedEntityGraphs;") || desc == format!("{namespace}NamedQueries;") {
                for inner in annotations::nested(Some(annotation), "value") {
                    self.class_annotation(inner, simple);
                }
            }
        }
    }

    fn add_graph(&mut self, annotation: &Annotation, simple: &str) {
        let names = annotations::strings(Some(annotation), "name");
        let key = names.first().map_or(simple, String::as_str).to_string();
        let nodes = self.graphs.entry(key).or_default();
        for node in annotations::nested(Some(annotation), "attributeNodes") {
            for value in annotations::strings(Some(node), "value") {
                if !nodes.contains(&value) {
                    nodes.push(value);
                }
            }
        }
    }

    fn named(&mut self, annotation: &Annotation) {
        let names = annotations::strings(Some(annotation), "name");
        let queries = annotations::strings(Some(annotation), "query");
        if let (Some(name), Some(query)) = (names.first(), queries.first()) {
            self.named_queries.insert(name.clone(), query.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::element_type;

    #[test]
    fn element_types() {
        assert_eq!(
            element_type(Some("Ljava/util/List<Lp/Item;>;")).as_deref(),
            Some("p/Item")
        );
        assert_eq!(
            element_type(Some("Ljava/util/Map<Lp/K;Lp/V<Lp/X;>;>;")).as_deref(),
            Some("p/V")
        );
        assert_eq!(
            element_type(Some("Ljava/util/Set<+Lp/Item;>;")).as_deref(),
            Some("p/Item")
        );
        assert_eq!(element_type(Some("Ljava/util/List<TT;>;")), None);
        assert_eq!(element_type(None), None);
    }
}
