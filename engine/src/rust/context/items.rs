use super::declarations::{entry, exposed, head_name, visibility, wrappers};
use super::shapes::{Signature, parameter_names};
use crate::context::{Member, MemberKind, Shape, Type, TypeKind, Visibility};
use crate::engine::source::{SourceFile, named_children};
use crate::rust::structure::{Function, functions};
use crate::rust::{attributes, is_test};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub struct Collected {
    pub file: String,
    pub package: String,
    pub declared: Vec<Type>,
    pub implemented: Vec<Implementation>,
}

pub struct Implementation {
    pub name: String,
    pub line: usize,
    pub implements: Option<String>,
    pub members: Vec<Member>,
}

struct Reader<'f> {
    file: &'f SourceFile,
    shown: &'f str,
    functions: HashMap<usize, Function>,
    wrappers: HashMap<String, HashSet<String>>,
    out: Vec<Collected>,
}

fn blank(name: String, kind: MemberKind, line: usize, visibility: Visibility) -> Member {
    Member {
        name,
        kind,
        line,
        visibility,
        parameters: 0,
        statements: 0,
        is_abstract: false,
        overrides: false,
        entry: false,
        shape: Shape::Body,
    }
}

impl Reader<'_> {
    fn name(&self, item: Node) -> String {
        item.child_by_field_name("name")
            .map_or_else(String::new, |name| self.file.text_of(name).to_string())
    }

    fn callable(&self, item: Node, visibility: Visibility, wrapped: Option<&HashSet<String>>) -> Member {
        let mut member = blank(self.name(item), MemberKind::Method, self.file.line(item), visibility);
        let (parameters, plain) = parameter_names(self.file, item);
        member.parameters = parameters.len() as u32;
        member.entry = entry(self.file, item);
        match item.child_by_field_name("body") {
            None => member.is_abstract = true,
            Some(body) => {
                let counted = self
                    .functions
                    .get(&item.start_byte())
                    .map_or(0, |found| found.statements);
                let signature = Signature {
                    file: self.file,
                    parameters: &parameters,
                    plain,
                    wrapped,
                };
                member.statements = counted + signature.arms(body);
                member.shape = signature.shape(body);
            }
        }
        member
    }

    fn tested(&self, item: Node) -> bool {
        is_test(&attributes(self.file, item))
    }

    fn callables(
        &self,
        body: Node,
        wrapped: Option<&HashSet<String>>,
        visibility: impl Fn(Node) -> Visibility,
    ) -> Vec<Member> {
        named_children(body)
            .into_iter()
            .filter(|item| matches!(item.kind(), "function_item" | "function_signature_item"))
            .filter(|item| !self.tested(*item))
            .map(|item| self.callable(item, visibility(item), wrapped))
            .collect()
    }

    fn fields(&self, item: Node) -> Vec<Member> {
        let Some(body) = item.child_by_field_name("body") else {
            return Vec::new();
        };
        named_children(body)
            .into_iter()
            .filter(|field| field.kind() == "field_declaration" && !self.tested(*field))
            .map(|field| {
                let seen = visibility(self.file, field);
                blank(self.name(field), MemberKind::Field, self.file.line(field), seen)
            })
            .collect()
    }

    fn declared(&self, item: Node, kind: TypeKind) -> Type {
        let visibility = visibility(self.file, item);
        let mut unit = Type {
            name: self.name(item),
            kind,
            line: self.file.line(item),
            visibility,
            data: false,
            supertypes: Vec::new(),
            members: Vec::new(),
        };
        if item.kind() == "trait_item" {
            if let Some(bounds) = item.child_by_field_name("bounds") {
                unit.supertypes = named_children(bounds)
                    .into_iter()
                    .filter_map(|b| head_name(self.file, b))
                    .collect();
            }
            if let Some(body) = item.child_by_field_name("body") {
                unit.members = self.callables(body, None, |_| visibility);
            }
        } else {
            unit.members = self.fields(item);
        }
        unit
    }

    fn implementation(&self, item: Node) -> Option<Implementation> {
        let name = head_name(self.file, item.child_by_field_name("type")?)?;
        let implements = item
            .child_by_field_name("trait")
            .and_then(|node| head_name(self.file, node));
        let body = item.child_by_field_name("body")?;
        let wrapped = self.wrappers.get(&name);
        let mut members = if implements.is_some() {
            let mut members = self.callables(body, wrapped, |_| Visibility::Exported);
            for member in &mut members {
                member.overrides = true;
            }
            members
        } else {
            self.callables(body, wrapped, |method| visibility(self.file, method))
        };
        if exposed(self.file, item) {
            for member in &mut members {
                member.entry = true;
            }
        }
        Some(Implementation {
            name,
            line: self.file.line(item),
            implements,
            members,
        })
    }

    fn module(&mut self, holder: Node, package: String) {
        let mut found = Collected {
            file: self.shown.to_string(),
            package: package.clone(),
            declared: Vec::new(),
            implemented: Vec::new(),
        };
        let mut free = Vec::new();
        self.wrappers = wrappers(self.file, holder);
        let mut nested = Vec::new();
        for item in named_children(holder) {
            if self.tested(item) {
                continue;
            }
            match item.kind() {
                "struct_item" | "enum_item" | "union_item" => found.declared.push(self.declared(item, TypeKind::Class)),
                "trait_item" => found.declared.push(self.declared(item, TypeKind::Interface)),
                "impl_item" => found.implemented.extend(self.implementation(item)),
                "function_item" => free.push(self.callable(item, visibility(self.file, item), None)),
                "const_item" | "static_item" => {
                    let seen = visibility(self.file, item);
                    let mut constant = blank(self.name(item), MemberKind::Field, self.file.line(item), seen);
                    constant.shape = Shape::Constant;
                    free.push(constant);
                }
                "mod_item" => {
                    if let Some(body) = item.child_by_field_name("body") {
                        nested.push((body, format!("{package}::{}", self.name(item))));
                    }
                }
                _ => {}
            }
        }
        if let Some(first) = free.first() {
            found.declared.push(Type {
                name: String::new(),
                kind: TypeKind::Module,
                line: first.line,
                visibility: Visibility::Exported,
                data: false,
                supertypes: Vec::new(),
                members: free,
            });
        }
        match self.out.iter_mut().find(|known| known.package == found.package) {
            Some(known) => known.absorb(found),
            None => self.out.push(found),
        }
        for (body, package) in nested {
            self.module(body, package);
        }
    }
}

pub fn of(file: &SourceFile, shown: &str, package: &str) -> Vec<Collected> {
    let root = file.tree.root_node();
    let inner: Vec<&str> = named_children(root)
        .into_iter()
        .filter(|item| item.kind() == "inner_attribute_item")
        .map(|item| file.text_of(item))
        .collect();
    if is_test(&inner) {
        return Vec::new();
    }
    let functions = functions(file)
        .into_iter()
        .map(|function| (function.at, function))
        .collect();
    let mut reader = Reader {
        file,
        shown,
        functions,
        wrappers: HashMap::new(),
        out: Vec::new(),
    };
    reader.module(root, package.to_string());
    reader.out
}
