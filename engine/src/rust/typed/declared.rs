use super::{Found, Held, Method, Opened, Shape, Trait, reach};
use crate::context::Visibility;
use crate::engine::source::{SourceFile, ancestor, named_children, parent};
use crate::rust::context::visibility;
use crate::rust::crates::Model;
use crate::rust::structure::inner_test;
use crate::rust::{attributes, is_test};
use tree_sitter::Node;

const THROUGH: &[&str] = &["Box", "Arc", "Rc"];
const MAYBE: &[&str] = &["Option", "Result"];
const COPY: &str = "Copy";
const READS_THROUGH: &str = "Deref";
const SELF: &str = "Self";

fn last_segment(text: &str) -> &str {
    text.rsplit("::").next().unwrap_or(text).trim()
}

pub fn generic(file: &SourceFile, at: Node, name: &str) -> bool {
    std::iter::successors(Some(at), |inner| parent(*inner))
        .filter_map(|inner| inner.child_by_field_name("type_parameters"))
        .flat_map(named_children)
        .filter_map(|parameter| parameter.child_by_field_name("name"))
        .any(|parameter| file.text_of(parameter) == name)
}

pub fn held<'f>(file: &'f SourceFile, model: &Model<'f>, node: Node<'f>) -> Option<Held> {
    let resolved = |node: Node<'f>, written: Node<'f>| {
        let id = model.resolve_type(node, file.text_of(written))?;
        Some(Held { id, wraps: 0 })
    };
    match node.kind() {
        "reference_type" => held(file, model, node.child_by_field_name("type")?),
        "generic_type" => {
            let base = node.child_by_field_name("type")?;
            let name = last_segment(file.text_of(base));
            let maybe = MAYBE.contains(&name);
            if !maybe && !THROUGH.contains(&name) {
                return resolved(node, base);
            }
            let arguments = node.child_by_field_name("type_arguments")?;
            let first = named_children(arguments)
                .into_iter()
                .find(|argument| argument.kind() != "lifetime")?;
            let inner = held(file, model, first)?;
            Some(Held {
                wraps: inner.wraps + usize::from(maybe),
                ..inner
            })
        }
        "type_identifier" if file.text_of(node) == SELF => held(
            file,
            model,
            ancestor(node, &["impl_item"])?.child_by_field_name("type")?,
        ),
        "type_identifier" if generic(file, node, file.text_of(node)) => None,
        "type_identifier" | "scoped_type_identifier" => resolved(node, node),
        _ => None,
    }
}

fn exported(file: &SourceFile, item: Node) -> bool {
    visibility(file, item) == Visibility::Exported
}

fn derives_copy(file: &SourceFile, item: Node) -> bool {
    attributes(file, item).iter().any(|attribute| {
        attribute.contains("derive") && attribute.split(|c: char| !c.is_alphanumeric()).any(|word| word == COPY)
    })
}

struct Reader<'r, 'f> {
    file: &'f SourceFile,
    shown: &'r str,
    model: &'r Model<'f>,
    found: Found,
}

pub fn of(opened: &Opened) -> Found {
    let Opened { file, shown, model, .. } = opened;
    let mut reader = Reader {
        file,
        shown,
        model,
        found: Found::default(),
    };
    reader.items(file.tree.root_node());
    reader.found
}

impl<'f> Reader<'_, 'f> {
    fn items(&mut self, holder: Node<'f>) {
        for item in named_children(holder) {
            if is_test(&attributes(self.file, item)) {
                continue;
            }
            let body = item.child_by_field_name("body");
            match item.kind() {
                "struct_item" | "enum_item" => self.shape(item),
                "function_item" => self.function(item),
                "impl_item" => self.implementation(item),
                "const_item" | "static_item" => self.constant(item),
                "trait_item" => self.behaviour(item),
                "mod_item" => {
                    if let Some(body) = body.filter(|body| !inner_test(self.file, *body)) {
                        self.items(body);
                    }
                }
                _ => {}
            }
        }
    }

    fn shape(&mut self, item: Node<'f>) {
        let Some(name) = item.child_by_field_name("name") else {
            return;
        };
        let written = self.file.text_of(name);
        let Some(id) = self.model.resolve_type(name, written) else {
            return;
        };
        let body = item.child_by_field_name("body");
        let fields = body
            .into_iter()
            .flat_map(named_children)
            .filter(|field| field.kind() == "field_declaration")
            .filter_map(|field| {
                let kind = held(self.file, self.model, field.child_by_field_name("type")?)?;
                Some((self.file.text_of(field.child_by_field_name("name")?).to_string(), kind))
            })
            .collect();
        if derives_copy(self.file, item) {
            self.found.copied.push(id.clone());
        }
        self.found.shapes.push(Shape {
            id,
            file: self.shown.to_string(),
            line: self.file.line(item),
            name: written.to_string(),
            exported: exported(self.file, item),
            fields,
        });
    }

    fn named(&self, item: Node<'f>) -> Option<String> {
        let name = item.child_by_field_name("name")?;
        self.model.resolve_type(name, self.file.text_of(name))
    }

    fn constant(&mut self, item: Node<'f>) {
        self.found.constants.extend(self.named(item));
    }

    fn behaviour(&mut self, item: Node<'f>) {
        let (Some(id), Some(body)) = (self.named(item), item.child_by_field_name("body")) else {
            return;
        };
        let changing = named_children(body)
            .into_iter()
            .filter(|member| matches!(member.kind(), "function_item" | "function_signature_item"))
            .filter(|member| self.receiver(*member) == Receiver::Changed)
            .filter_map(|member| member.child_by_field_name("name"))
            .map(|name| self.file.text_of(name).to_string())
            .collect();
        self.found.traits.push(Trait {
            id,
            reach: reach(self.file, item),
            changing,
        });
    }

    fn function(&mut self, item: Node<'f>) {
        let Some(path) = self.named(item) else { return };
        let returns = item
            .child_by_field_name("return_type")
            .and_then(|kind| held(self.file, self.model, kind));
        self.found.functions.push((path, returns));
    }

    fn implementation(&mut self, item: Node<'f>) {
        let owner = item
            .child_by_field_name("type")
            .and_then(|kind| held(self.file, self.model, kind));
        let (Some(owner), Some(body)) = (owner.filter(|owner| owner.wraps == 0), item.child_by_field_name("body"))
        else {
            return;
        };
        let of_trait = item.child_by_field_name("trait");
        match of_trait.map(|named| last_segment(self.file.text_of(named))) {
            Some(COPY) => self.found.copied.push(owner.id.clone()),
            Some(READS_THROUGH) => self.found.read_through.push(owner.id.clone()),
            _ => {}
        }
        for method in named_children(body)
            .into_iter()
            .filter(|member| member.kind() == "function_item")
        {
            if is_test(&attributes(self.file, method)) {
                continue;
            }
            let Some(name) = method.child_by_field_name("name") else {
                continue;
            };
            let receiver = self.receiver(method);
            let returns = method.child_by_field_name("return_type");
            let written = Method {
                file: self.shown.to_string(),
                line: self.file.line(method),
                name: self.file.text_of(name).to_string(),
                exported: exported(self.file, method),
                changes: receiver != Receiver::Shared,
                consumes: receiver == Receiver::Owned,
                in_trait: of_trait.is_some(),
                returns: returns.and_then(|kind| held(self.file, self.model, kind)),
            };
            self.found.methods.push((owner.id.clone(), written));
        }
    }

    fn receiver(&self, method: Node<'f>) -> Receiver {
        let parameters = method
            .child_by_field_name("parameters")
            .map(named_children)
            .unwrap_or_default();
        let written = parameters.into_iter().find_map(|parameter| match parameter.kind() {
            "self_parameter" => Some(self.file.text_of(parameter)),
            "parameter" => {
                let own = parameter
                    .child_by_field_name("pattern")
                    .is_some_and(|name| name.kind() == "self");
                own.then(|| {
                    parameter
                        .child_by_field_name("type")
                        .map(|kind| self.file.text_of(kind))
                })
                .flatten()
            }
            _ => None,
        });
        let Some(written) = written else {
            return Receiver::Shared;
        };
        let borrowed = written.contains('&');
        let counted = ["Arc", "Rc"].iter().any(|name| written.contains(&format!("{name}<")));
        let mutable = written.split(|c: char| !c.is_alphanumeric()).any(|word| word == "mut");
        match (borrowed, mutable, counted) {
            (true, true, _) => Receiver::Changed,
            (true, false, _) | (_, _, true) => Receiver::Shared,
            _ => Receiver::Owned,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Receiver {
    Shared,
    Changed,
    Owned,
}
