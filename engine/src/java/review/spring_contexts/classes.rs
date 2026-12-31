//! What a test class says about the Spring context it runs in.
use crate::java::review::source::{At, Source, Span};

#[derive(Debug, PartialEq)]
pub struct TestClass<'a> {
    pub file: &'a str,
    pub name: &'a str,
    pub parent: Option<&'a str>,
    pub package: String,
    pub line: u32,
    pub is_abstract: bool,
    pub has_tests: bool,
    pub annotations: Vec<String>,
    /// The mock beans, each with its annotation and its type.
    pub mocks: Vec<String>,
    /// Whether something in it gives it a context that no other class shares.
    pub has_own_context: bool,
}

struct Annotation<'a> {
    name: &'a str,
    text: String,
    end: At,
}

fn is_test(name: &str) -> bool {
    matches!(
        name,
        "Test" | "ParameterizedTest" | "RepeatedTest" | "TestFactory" | "TestTemplate"
    )
}

fn is_mock(name: &str) -> bool {
    matches!(name, "MockBean" | "MockitoBean" | "SpyBean" | "MockitoSpyBean")
}

fn gives_own_context(name: &str) -> bool {
    matches!(
        name,
        "DynamicPropertySource"
            | "ServiceConnection"
            | "Container"
            | "TestConfiguration"
            | "Configuration"
            | "SpringBootConfiguration"
            | "SpringBootApplication"
            | "TestBean"
            | "Nested"
    )
}

/// One past the dotted name that starts at `from`.
fn dotted_end(source: &Source, from: At) -> At {
    let mut end = from + 1;
    while source.text(end) == "." && source.is_name(end + 1) {
        end += 2;
    }
    end
}

fn annotation_at<'a>(source: &Source<'a>, at: At) -> Annotation<'a> {
    let name_end = dotted_end(source, at + 1);
    let name = source.text(name_end - 1);
    let closed = source.text(name_end) == "(" && source.partner(name_end) > name_end;
    let end = if closed { source.partner(name_end) + 1 } else { name_end };
    let written = source.joined(Span::new(name_end, end));
    let arguments = if written == "()" { "" } else { &written };
    Annotation {
        name,
        text: format!("@{name}{arguments}"),
        end,
    }
}

/// The annotations of a span right inside the bracket at `opener`.
fn annotations_in<'a>(source: &Source<'a>, span: Span, opener: At) -> Vec<Annotation<'a>> {
    (span.from..span.to)
        .filter(|at| source.text(*at) == "@" && source.opener(*at) == opener && source.text(at + 1) != "interface")
        .map(|at| annotation_at(source, at))
        .collect()
}

/// The type of the field that an annotation before `from` belongs to.
fn mocked_type(source: &Source, from: At) -> String {
    let mut start = from;
    while source.text(start) == "@" {
        start = annotation_at(source, start).end;
    }
    let end = source.find(start, |text| matches!(text, ";" | "=" | "{" | "("));
    let mut texts: Vec<&str> = source
        .slice(Span::new(start, end.unwrap_or(start)))
        .iter()
        .map(|token| token.text)
        .filter(|text| {
            !matches!(
                *text,
                "private" | "protected" | "public" | "static" | "final" | "transient"
            )
        })
        .collect();
    texts.pop();
    let written = texts.concat();
    let is_word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut plain = written.as_str();
    while let Some((qualifier, rest)) = plain.split_once('.') {
        if qualifier.is_empty() || !qualifier.bytes().all(is_word) {
            break;
        }
        plain = rest;
    }
    plain.to_string()
}

fn package_of(source: &Source) -> String {
    if source.text(0) == "package" {
        source.joined(Span::new(1, dotted_end(source, 1)))
    } else {
        String::new()
    }
}

/// The class that a test file declares first.
pub fn test_class<'a>(file: &'a str, text: &'a str) -> Option<TestClass<'a>> {
    let source = Source::read(text, false);
    let declaration = (0..source.len()).find(|at| {
        source.opener(*at) == -1
            && matches!(source.text(*at), "class" | "interface" | "enum" | "record")
            && source.text(at - 1) != "@"
    })?;
    let body = source.find(declaration + 1, |text| text == "{")?;
    if source.text(declaration) != "class" {
        return None;
    }
    let before = (0..declaration).rfind(|at| source.opener(*at) == -1 && source.text(*at) == ";");
    let head = Span::new(before.map_or(0, |at| at + 1), declaration);
    let end = if source.partner(body) > body {
        source.partner(body)
    } else {
        source.len()
    };
    let members = annotations_in(&source, Span::new(body, end), body);
    let extends = source
        .find(declaration + 1, |text| text == "extends")
        .filter(|at| *at <= body);
    Some(TestClass {
        file,
        name: source.text(declaration + 1),
        parent: extends.map(|at| source.text(dotted_end(&source, at + 1) - 1)),
        package: package_of(&source),
        line: source.line(declaration + 1),
        is_abstract: source.has_text(head, |text| text == "abstract"),
        has_tests: members.iter().any(|annotation| is_test(annotation.name)),
        annotations: annotations_in(&source, head, -1)
            .into_iter()
            .map(|annotation| annotation.text)
            .collect(),
        mocks: members
            .iter()
            .filter(|annotation| is_mock(annotation.name))
            .map(|annotation| format!("{} {}", annotation.text, mocked_type(&source, annotation.end)))
            .collect(),
        has_own_context: members.iter().any(|annotation| gives_own_context(annotation.name)),
    })
}
