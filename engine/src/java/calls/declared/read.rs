use super::super::{Request, Unit, refuse};
use super::Declared;
use crate::context::calls::{Function, Parameter, ReturnType};
use crate::engine::source::children;
use crate::java::fields::Fields;
use crate::java::helpers::has_modifier;
use crate::java::types::index::simple_name;
use crate::java::types::model::Type;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{Resolver, enclosing_type};
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) struct Reading<'a> {
    pub project: &'a JavaProject,
    pub request: &'a Request<'a>,
    pub unit: &'a Unit,
    pub resolver: Resolver<'a>,
    pub types: &'a HashMap<String, usize>,
    pub subclasses: &'a refuse::Subclasses,
}

fn bare(text: &str) -> &str {
    simple_name(text.split('<').next().unwrap_or_default())
}

impl Reading<'_> {
    pub fn method(&self, node: Node) -> Option<Declared> {
        let (file, scope) = (&self.unit.file, &self.unit.scope);
        let class = enclosing_type(file, scope, node)?;
        let info = self.project.index.get(&class)?;
        let name = file.text_of(node.field("name")?).to_string();
        let (erased, generic, varargs) = self.resolver.parameters(node.field("parameters"));
        let method = refuse::Method {
            node,
            info,
            name: &name,
            parameters: erased.len(),
        };
        let mut function = self.function(node, &method);
        let package = format!("{}.", scope.package);
        function.name = format!("{}.{name}", class.strip_prefix(&package).unwrap_or(&class));
        Some(Declared {
            erased: erased.iter().map(Type::name).collect(),
            varargs,
            generic: generic
                .iter()
                .map(|kind| kind.contains(&|part| matches!(part, Type::Variable(_))))
                .collect(),
            dynamic: !has_modifier(node, "static") && !has_modifier(node, "private"),
            function,
            method: name,
            class,
        })
    }

    fn function(&self, node: Node, method: &refuse::Method) -> Function {
        let return_type = self.return_type(node);
        let asynchronous = return_type
            .as_ref()
            .is_some_and(|kind| matches!(bare(&kind.text), "CompletableFuture" | "CompletionStage" | "Future"));
        Function {
            result: None,
            shaped: false,
            file: self.unit.relative.clone(),
            line: node.field("name").map_or(0, |it| it.start_position().row + 1),
            name: String::new(),
            exported: refuse::visible(node, method.info.is_interface),
            params: self.parameters(node.field("parameters")),
            return_type,
            asynchronous,
            incomplete: self.refused(method).map(String::from),
            calls: Vec::new(),
        }
    }

    fn refused(&self, method: &refuse::Method) -> Option<&'static str> {
        refuse::Declaration {
            project: self.project,
            request: self.request,
            unit: self.unit,
            resolver: &self.resolver,
            subclasses: self.subclasses,
            method,
        }
        .reason()
    }

    fn return_type(&self, node: Node) -> Option<ReturnType> {
        let kind = node.field("type").filter(|kind| kind.kind() != "void_type")?;
        let text = self.unit.file.text_of(kind).to_string();
        let shared = self.types.get(bare(&text)).is_some_and(|times| *times > 1);
        let named = matches!(
            kind.kind(),
            "type_identifier" | "scoped_type_identifier" | "generic_type"
        );
        Some(ReturnType { text, named, shared })
    }

    fn parameters(&self, list: Option<Node>) -> Vec<Parameter> {
        list.map_or_default(children)
            .into_iter()
            .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
            .map(|part| self.parameter(part))
            .collect()
    }

    fn parameter(&self, part: Node) -> Parameter {
        let declarator = || {
            children(part)
                .into_iter()
                .find(|child| child.kind() == "variable_declarator")
        };
        let written = part
            .field("name")
            .or_else(|| declarator().and_then(|found| found.field("name")));
        Parameter {
            tested: false,
            bag: false,
            name: written.map_or_else(String::new, |it| self.unit.file.text_of(it).to_string()),
            optional: false,
            rest: part.kind() == "spread_parameter",
        }
    }
}
