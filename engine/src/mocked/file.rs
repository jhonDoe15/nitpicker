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
        node.child_by_field_name(name).map_or("", |part| self.of(part))
    }

    pub(super) fn arguments(call: Node<'a>) -> Vec<Node<'a>> {
        call.child_by_field_name("arguments").map_or_default(children)
    }

    pub(super) fn marks(&self, declaration: Node) -> Vec<(&'a str, &'a str)> {
        let modifiers = children(declaration)
            .into_iter()
            .find(|part| part.kind() == "modifiers");
        modifiers
            .map_or_default(children)
            .into_iter()
            .filter_map(|mark| {
                let name = self.of(mark.child_by_field_name("name")?);
                Some((name.rsplit('.').next().unwrap_or(name), self.field(mark, "arguments")))
            })
            .collect()
    }

    pub(super) fn creates_mock(&self, value: Node<'a>) -> bool {
        value.kind() == "method_invocation"
            && self.field(value, "name") == "mock"
            && matches!(self.field(value, "object"), "" | "Mockito")
            && Self::arguments(value).len() <= 1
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

/// What the class of a test file declares.
#[derive(Default)]
struct Class<'a> {
    /// Every field, with whether it always holds a mock.
    fields: HashMap<&'a str, bool>,
    injected: Vec<&'a str>,
    methods: Vec<Node<'a>>,
    assigned: Vec<Node<'a>>,
    inherits: bool,
}

impl<'a> Class<'a> {
    fn read(source: &Source<'a>, root: Node<'a>) -> Class<'a> {
        let mut class = Class::default();
        Source::walk(root, 0, &mut |node| match node.kind() {
            "field_declaration" => class.field(source, node),
            "class_declaration" => class.inherits |= node.child_by_field_name("superclass").is_some(),
            "method_declaration" => class.methods.push(node),
            "assignment_expression" => class.assigned.push(node),
            _ => {}
        });
        for assignment in &class.assigned {
            let name = source.field(*assignment, "left");
            let name = name.strip_prefix("this.").unwrap_or(name);
            let value = assignment.child_by_field_name("right");
            if let Some(known) = class.fields.get_mut(name) {
                *known = value.is_some_and(|value| source.creates_mock(value));
            }
        }
        class
    }

    fn field(&mut self, source: &Source<'a>, node: Node<'a>) {
        if source.marks(node).iter().any(|(name, _)| *name == "InjectMocks") {
            let declarators = children(node).into_iter();
            let declarators = declarators.filter(|part| part.kind() == "variable_declarator");
            self.injected.extend(declarators.map(|part| source.field(part, "name")));
        }
        let mut declared = HashMap::new();
        source.declare(node, &mut declared);
        for (name, mock) in declared {
            *self.fields.entry(name).or_insert(mock) &= mock;
        }
    }
}

/// The body of a test that expects no exception.
fn test_body<'a>(source: &Source<'a>, method: Node<'a>) -> Option<Node<'a>> {
    let marks = source.marks(method);
    let test = marks
        .iter()
        .any(|(name, arguments)| name.ends_with("Test") && !arguments.contains("expected"));
    method.child_by_field_name("body").filter(|_| test)
}

pub fn asserted_mocks(text: &str) -> Vec<(usize, String)> {
    let mut parser = Parser::new();
    if !["@Mock", "mock("].iter().any(|mark| text.contains(mark))
        || UNKNOWN_ANSWERS.iter().any(|mark| text.contains(mark))
        || parser.set_language(&tree_sitter_java::LANGUAGE.into()).is_err()
    {
        return Vec::new();
    }
    let Some(tree) = parser.parse(text, None) else {
        return Vec::new();
    };
    let source = Source { text };
    let class = Class::read(&source, tree.root_node());
    if class.inherits {
        return Vec::new();
    }
    let stubs = source.stubs(tree.root_node());
    let mocks = class.fields.iter().filter(|(_, mock)| **mock);
    let mocked: HashSet<&str> = mocks.map(|(name, _)| *name).collect();
    if source.hands_out(tree.root_node(), &mocked, &class.injected) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for method in &class.methods {
        let Some(body) = test_body(&source, *method) else {
            continue;
        };
        let parameters = method.child_by_field_name("parameters").map_or_default(children);
        let parameters: Vec<&str> = parameters.into_iter().map(|one| source.field(one, "name")).collect();
        found.extend(source.method(body, &parameters, &class.fields, &stubs, &class.injected));
    }
    found.into_iter().map(|(line, mock)| (line, mock.to_string())).collect()
}
