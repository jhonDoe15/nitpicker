//! Reads the parameter types a method of the type model shows.
use crate::java::types::model::Type;

const PRIMITIVES: &[&str] = &["int", "long", "short", "byte", "char", "boolean", "float", "double"];

/// The parameter types of a method as its `shown` text writes them (`java.util.Collection<? extends E>,int...`), with
/// bounded wildcards kept; names in `variables` are type variables.
pub fn shown_parameters(text: &str, variables: &[String]) -> Option<Vec<Type>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    let mut reader = Reader { rest: text, variables };
    let found = reader.listed()?;
    reader.rest.is_empty().then_some(found)
}

struct Reader<'a> {
    rest: &'a str,
    variables: &'a [String],
}

impl Reader<'_> {
    /// Moves past spaces and annotations.
    fn skip(&mut self) {
        self.rest = self.rest.trim_start_matches(' ');
        while self.rest.starts_with('@') {
            self.rest = self.rest.trim_start_matches(|c| c != ' ').trim_start_matches(' ');
        }
    }

    fn eat(&mut self, word: &str) -> bool {
        let after = self.rest.strip_prefix(word);
        self.rest = after.unwrap_or(self.rest);
        after.is_some()
    }

    /// Types with commas between them, at least one.
    fn listed(&mut self) -> Option<Vec<Type>> {
        let mut found = vec![self.kind()?];
        self.skip();
        while self.eat(",") {
            found.push(self.kind()?);
            self.skip();
        }
        Some(found)
    }

    fn kind(&mut self) -> Option<Type> {
        self.skip();
        if self.eat("?") {
            return self.wildcard();
        }
        let name = self.name()?;
        let mut arguments = Vec::new();
        if self.eat("<") {
            arguments = self.listed()?;
            self.eat(">").then_some(())?;
        }
        let primitive = PRIMITIVES.iter().find(|primitive| **primitive == name);
        let mut kind = match primitive {
            Some(primitive) => Type::Primitive(primitive),
            None if arguments.is_empty() && self.variables.contains(&name) => Type::Variable(name),
            None => Type::Class(name, arguments),
        };
        while self.eat("[]") || self.eat("...") {
            kind = Type::Array(Box::new(kind));
        }
        Some(kind)
    }

    fn wildcard(&mut self) -> Option<Type> {
        self.skip();
        let is_lower = self.eat("super ");
        if !is_lower && !self.eat("extends ") {
            return Some(Type::Wildcard);
        }
        Some(Type::Bounded(is_lower, Box::new(self.kind()?)))
    }

    /// A class name; the dots of `...` behind it are no part of it.
    fn name(&mut self) -> Option<String> {
        let in_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '.');
        let end = self.rest.find(|c| !in_name(c)).unwrap_or(self.rest.len());
        let name = self.rest[..end].split("...").next().unwrap_or_default().to_string();
        self.rest = &self.rest[name.len()..];
        (!name.is_empty()).then_some(name)
    }
}
