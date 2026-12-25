use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::{ClassFile, Options};
use serde_json::{Map, Value, json};

const ANNOTATION_FLAG: u32 = 0x2000;
const ANNOTATION_MARK: &str = "RuntimeVisible";
const CONDITIONAL: &str = "org/springframework/boot/autoconfigure/condition/ConditionalOnProperty";
const VALUE: &str = "org/springframework/beans/factory/annotation/Value";
const PROPERTIES: &str = "org/springframework/boot/context/properties/ConfigurationProperties";

#[derive(Default)]
pub(super) struct Facts {
    metas: Map<String, Value>,
    conditions: Vec<Value>,
    values: Vec<String>,
    prefixes: Vec<String>,
}

fn holds(bytes: &[u8], needle: &str) -> bool {
    let needle = needle.as_bytes();
    bytes
        .windows(needle.len())
        .any(|window| window[0] == needle[0] && window == needle)
}

fn type_of(annotation: &Annotation) -> &str {
    let desc: &str = &annotation.desc;
    desc.strip_prefix('L')
        .and_then(|inner| inner.strip_suffix(';'))
        .unwrap_or(desc)
}

fn texts(element: &Element, found: &mut Vec<String>) {
    match element {
        Element::Text(text) => found.push(text.to_string()),
        Element::Array(elements) => elements.iter().for_each(|element| texts(element, found)),
        _ => {}
    }
}

fn strings(annotation: &Annotation, element: &str) -> Vec<String> {
    let mut found = Vec::new();
    annotation
        .values
        .iter()
        .filter(|(name, _)| &**name == element)
        .for_each(|(_, value)| texts(value, &mut found));
    found
}

fn members(class: &ClassFile) -> impl Iterator<Item = &Annotation> {
    let fields = class.fields.iter().flat_map(|field| &field.visible_annotations);
    let methods = class.methods.iter().flat_map(|method| {
        method
            .visible_annotations
            .iter()
            .chain(method.visible_parameter_annotations.iter().flatten())
    });
    fields.chain(methods)
}

impl Facts {
    pub(super) fn add(&mut self, bytes: &[u8], reads_keys: bool) -> Option<()> {
        if !holds(bytes, ANNOTATION_MARK) {
            return Some(());
        }
        let class = ClassFile::read(
            bytes,
            Options {
                skip_code: true,
                skip_debug: true,
                skip_frames: true,
            },
        )
        .ok()?;
        if class.access & ANNOTATION_FLAG != 0 && !class.visible_annotations.is_empty() {
            let types: Vec<&str> = class.visible_annotations.iter().map(type_of).collect();
            self.metas.insert(class.name.to_string(), json!(types));
        }
        if reads_keys && [CONDITIONAL, VALUE, PROPERTIES].iter().any(|name| holds(bytes, name)) {
            for annotation in class.visible_annotations.iter().chain(members(&class)) {
                self.add_keys(annotation);
            }
        }
        self.is_exact().then_some(())
    }

    fn is_exact(&self) -> bool {
        let metas = self.metas.iter().flat_map(|(name, types)| {
            std::iter::once(name.as_str()).chain(types.as_array().into_iter().flatten().filter_map(Value::as_str))
        });
        let conditions = self.conditions.iter().map(Value::to_string);
        let mut keys = self.values.iter().chain(&self.prefixes).map(String::as_str);
        let lossy = |text: &str| text.contains('\u{FFFD}');
        !(metas.into_iter().any(lossy) || keys.any(lossy) || conditions.into_iter().any(|condition| lossy(&condition)))
    }

    fn add_keys(&mut self, annotation: &Annotation) {
        match type_of(annotation) {
            CONDITIONAL => {
                let prefix = strings(annotation, "prefix").into_iter().next().unwrap_or_default();
                let mut names = strings(annotation, "name");
                names.extend(strings(annotation, "value"));
                self.conditions.push(json!([prefix, names]));
            }
            VALUE => self.values.extend(strings(annotation, "value")),
            PROPERTIES => {
                self.prefixes.extend(strings(annotation, "prefix"));
                self.prefixes.extend(strings(annotation, "value"));
            }
            _ => {}
        }
    }

    pub(super) fn json(self) -> Value {
        json!({"metas": self.metas, "conditions": self.conditions, "values": self.values, "prefixes": self.prefixes})
    }
}
