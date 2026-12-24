use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Parser};

const UNKNOWN_ANSWERS: [&str; 12] = [
    ".then(",
    ".will(",
    ".given(",
    "thenAnswer",
    "doAnswer",
    "willAnswer",
    "CallRealMethod",
    "callRealMethod",
    "CALLS_REAL",
    "RETURNS_",
    "withSettings",
    "then(AdditionalAnswers",
];
const MARKS: [&str; 3] = ["Mock", "MockBean", "MockitoBean"];
const DEPTH: usize = 100;

pub(super) type Stubs<'a> = HashMap<(&'a str, &'a str), Vec<&'a str>>;

pub(super) fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

pub(super) struct Source<'a> {
    pub(super) text: &'a str,
}

impl<'a> Source<'a> {
    pub(super) fn of(&self, node: Node) -> &'a str {
        &self.text[node.byte_range()]
    }

    pub(super) fn field(&self, node: Node, name: &str) -> &'a str {
        node.child_by_field_name(name)
            .map_or("", |part| self.of(part))
    }

    pub(super) fn arguments(&self, call: Node<'a>) -> Vec<Node<'a>> {
        call.child_by_field_name("arguments")
            .map(children)
            .unwrap_or_default()
    }

    pub(super) fn marks(&self, declaration: Node) -> Vec<(&'a str, &'a str)> {
        let modifiers = children(declaration)
            .into_iter()
            .find(|part| part.kind() == "modifiers");
        modifiers
            .map(children)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|mark| {
                let name = self.of(mark.child_by_field_name("name")?);
                Some((
                    name.rsplit('.').next().unwrap_or(name),
                    self.field(mark, "arguments"),
                ))
            })
            .collect()
    }

    pub(super) fn creates_mock(&self, value: Node<'a>) -> bool {
        value.kind() == "method_invocation"
            && self.field(value, "name") == "mock"
            && matches!(self.field(value, "object"), "" | "Mockito")
            && self.arguments(value).len() <= 1
    }

    pub(super) fn declare(&self, declaration: Node<'a>, mocks: &mut HashMap<&'a str, bool>) {
        let marked = self
            .marks(declaration)
            .iter()
            .any(|(name, arguments)| MARKS.contains(name) && !arguments.contains("answer"));
        for part in children(declaration) {
            if part.kind() != "variable_declarator" {
                continue;
            }
            let value = part.child_by_field_name("value");
            let is_mock = value.map_or(marked, |value| self.creates_mock(value));
            mocks.insert(self.field(part, "name"), is_mock);
        }
    }

    pub(super) fn walk(node: Node<'a>, depth: usize, visit: &mut dyn FnMut(Node<'a>)) {
        for child in children(node) {
            visit(child);
            if depth < DEPTH {
                Self::walk(child, depth + 1, visit);
            }
        }
    }
}

pub fn asserted_mocks(text: &str) -> Vec<(usize, String)> {
    let mut parser = Parser::new();
    if !["@Mock", "mock("].iter().any(|mark| text.contains(mark))
        || UNKNOWN_ANSWERS.iter().any(|mark| text.contains(mark))
        || parser
            .set_language(&tree_sitter_java::LANGUAGE.into())
            .is_err()
    {
        return Vec::new();
    }
    let Some(tree) = parser.parse(text, None) else {
        return Vec::new();
    };
    let source = Source { text };
    let mut fields = HashMap::new();
    let mut methods = Vec::new();
    let mut assigned = Vec::new();
    let mut inherited = false;
    let mut injected = Vec::new();
    Source::walk(tree.root_node(), 0, &mut |node| match node.kind() {
        "field_declaration" => {
            if source
                .marks(node)
                .iter()
                .any(|(name, _)| *name == "InjectMocks")
            {
                injected.extend(
                    children(node)
                        .into_iter()
                        .filter(|part| part.kind() == "variable_declarator")
                        .map(|part| source.field(part, "name")),
                );
            }
            let mut declared = HashMap::new();
            source.declare(node, &mut declared);
            for (name, mock) in declared {
                *fields.entry(name).or_insert(mock) &= mock;
            }
        }
        "class_declaration" => inherited |= node.child_by_field_name("superclass").is_some(),
        "method_declaration" => methods.push(node),
        "assignment_expression" => assigned.push(node),
        _ => {}
    });
    if inherited {
        return Vec::new();
    }
    for assignment in assigned {
        let name = source.field(assignment, "left");
        let name = name.strip_prefix("this.").unwrap_or(name);
        let value = assignment.child_by_field_name("right");
        if let Some(known) = fields.get_mut(name) {
            *known = value.is_some_and(|value| source.creates_mock(value));
        }
    }
    let stubs = source.stubs(tree.root_node());
    let mocked: HashSet<&str> = fields
        .iter()
        .filter_map(|(name, mock)| mock.then_some(*name))
        .collect();
    if source.hands_out(tree.root_node(), &mocked, &injected) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for method in methods {
        let test = source
            .marks(method)
            .iter()
            .any(|(name, arguments)| name.ends_with("Test") && !arguments.contains("expected"));
        if let Some(body) = method.child_by_field_name("body").filter(|_| test) {
            let parameters: Vec<&str> = method
                .child_by_field_name("parameters")
                .map(children)
                .unwrap_or_default()
                .into_iter()
                .map(|one| source.field(one, "name"))
                .collect();
            found.extend(source.method(body, &parameters, &fields, &stubs, &injected));
        }
    }
    found
        .into_iter()
        .map(|(line, mock)| (line, mock.to_string()))
        .collect()
}
