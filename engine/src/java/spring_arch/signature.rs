//! Generic types the way ArchUnit models them (`JavaType`), read from class file descriptors and `Signature`
//! attributes (JVMS 4.7.9.1). Class names are binary names with dots: `p.Outer$Inner`.

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum JType {
    Primitive(char),
    /// A class type with the type arguments of its last segment (`Outer<A>.Inner<B>` keeps `B`); inside type
    /// arguments the inner segment is dropped, as ArchUnit reads it.
    Class(String, Vec<JType>),
    Variable(String),
    /// A wildcard argument: its upper and lower bounds as written (`?` has neither).
    Wildcard(Vec<JType>, Vec<JType>),
    Array(Box<JType>),
}

/// A type parameter with its bounds: the class bound, if written, then the interface bounds.
pub type Parameter = (String, Vec<JType>);

pub struct ClassSignature {
    pub parameters: Vec<Parameter>,
    pub superclass: Option<JType>,
    pub interfaces: Vec<JType>,
}

pub struct MethodSignature {
    pub parameters: Vec<Parameter>,
    pub arguments: Vec<JType>,
    pub returns: JType,
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
    /// Inside type arguments ArchUnit drops an inner class segment (`Outer<A>.Inner<B>` reads as `Outer<A, B>`).
    in_arguments: bool,
    depth: usize,
    nested: usize,
}

const MAX_DEPTH: usize = 64;
const MAX_DIMENSIONS: usize = 255;
const MAX_NESTED: usize = 320;

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        Reader {
            text: text.as_bytes(),
            at: 0,
            in_arguments: false,
            depth: 0,
            nested: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn eat(&mut self, letter: u8) -> bool {
        let found = self.peek() == Some(letter);
        self.at += usize::from(found);
        found
    }

    fn until(&mut self, stops: &[u8]) -> String {
        let start = self.at;
        while self.peek().is_some_and(|letter| !stops.contains(&letter)) {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.text[start..self.at]).into_owned()
    }

    fn kind(&mut self) -> Option<JType> {
        let start = self.at;
        while self.eat(b'[') {}
        let dimensions = self.at - start;
        if dimensions > MAX_DIMENSIONS || self.nested + dimensions > MAX_NESTED {
            return None;
        }
        self.nested += dimensions;
        let element = self.element();
        self.nested -= dimensions;
        let element = element?;
        Some((0..dimensions).fold(element, |inner, _| JType::Array(Box::new(inner))))
    }

    fn element(&mut self) -> Option<JType> {
        let letter = self.peek()?;
        self.at += 1;
        Some(match letter {
            b'L' => self.class()?,
            b'T' => {
                let name = self.until(b";");
                self.eat(b';').then_some(JType::Variable(name))?
            }
            b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' | b'V' => JType::Primitive(char::from(letter)),
            _ => return None,
        })
    }

    fn class(&mut self) -> Option<JType> {
        let mut name = self.until(b"<;.").replace('/', ".");
        let mut arguments = self.arguments()?;
        while self.eat(b'.') {
            let inner = self.until(b"<;.");
            if self.in_arguments {
                arguments.extend(self.arguments()?);
            } else {
                name.push('$');
                name.push_str(&inner);
                arguments = self.arguments()?;
            }
        }
        self.eat(b';').then_some(JType::Class(name, arguments))
    }

    fn arguments(&mut self) -> Option<Vec<JType>> {
        let mut arguments = Vec::new();
        if !self.eat(b'<') {
            return Some(arguments);
        }
        if self.depth >= MAX_DEPTH || self.nested >= MAX_NESTED {
            return None;
        }
        self.depth += 1;
        self.nested += 1;
        let outer = std::mem::replace(&mut self.in_arguments, true);
        while !self.eat(b'>') {
            arguments.push(match self.peek()? {
                b'*' => {
                    self.at += 1;
                    JType::Wildcard(Vec::new(), Vec::new())
                }
                b'+' => {
                    self.at += 1;
                    JType::Wildcard(vec![self.kind()?], Vec::new())
                }
                b'-' => {
                    self.at += 1;
                    JType::Wildcard(Vec::new(), vec![self.kind()?])
                }
                _ => self.kind()?,
            });
        }
        self.in_arguments = outer;
        self.depth -= 1;
        self.nested -= 1;
        Some(arguments)
    }

    fn parameters(&mut self) -> Option<Vec<Parameter>> {
        let mut parameters = Vec::new();
        if !self.eat(b'<') {
            return Some(parameters);
        }
        while !self.eat(b'>') {
            let name = self.until(b":");
            if self.peek() != Some(b':') {
                return None;
            }
            let mut bounds = Vec::new();
            while self.eat(b':') {
                if !matches!(self.peek(), Some(b':')) {
                    bounds.push(self.kind()?);
                }
            }
            parameters.push((name, bounds));
        }
        Some(parameters)
    }
}

pub fn field(text: &str) -> Option<JType> {
    Reader::new(text).kind()
}

pub fn class(text: &str) -> Option<ClassSignature> {
    let mut reader = Reader::new(text);
    let parameters = reader.parameters()?;
    let superclass = reader.kind()?;
    let mut interfaces = Vec::new();
    while reader.peek().is_some() {
        interfaces.push(reader.kind()?);
    }
    Some(ClassSignature {
        parameters,
        superclass: Some(superclass),
        interfaces,
    })
}

/// A method descriptor or signature. A `throws` part after the return type is not read.
pub fn method(text: &str) -> Option<MethodSignature> {
    let mut reader = Reader::new(text);
    let parameters = reader.parameters()?;
    if !reader.eat(b'(') {
        return None;
    }
    let mut arguments = Vec::new();
    while !reader.eat(b')') {
        arguments.push(reader.kind()?);
    }
    Some(MethodSignature {
        parameters,
        arguments,
        returns: reader.kind()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_generic_classes_and_wildcards() {
        let found = field("Lp/Outer<TT;>.Inner<+Lp/A;*-[I>;").expect("type");
        let expected = JType::Class(
            "p.Outer$Inner".into(),
            vec![
                JType::Wildcard(vec![JType::Class("p.A".into(), vec![])], vec![]),
                JType::Wildcard(vec![], vec![]),
                JType::Wildcard(vec![], vec![JType::Array(Box::new(JType::Primitive('I')))]),
            ],
        );
        assert_eq!(found, expected);
        let argument = field("Ljava/util/List<Lp/Outer<TT;>.Inner<Lp/B;>;>;").expect("type");
        let outer = JType::Class(
            "p.Outer".into(),
            vec![JType::Variable("T".into()), JType::Class("p.B".into(), vec![])],
        );
        assert_eq!(argument, JType::Class("java.util.List".into(), vec![outer]));
    }

    #[test]
    fn reads_type_parameters_with_interface_bounds() {
        let found = class("<T:Ljava/lang/Object;U::Lp/B;>Lp/Base<TT;>;Lp/I;").expect("class");
        assert_eq!(
            found.parameters[1],
            ("U".to_string(), vec![JType::Class("p.B".into(), vec![])])
        );
        assert_eq!(found.interfaces.len(), 1);
        let method = method("<X:Ljava/lang/Object;>(TX;[J)V^Ljava/io/IOException;").expect("method");
        assert_eq!(method.arguments.len(), 2);
        assert_eq!(method.returns, JType::Primitive('V'));
        assert!(field(&format!("{}I", "[".repeat(255))).is_some());
        let deep = format!("{}Lp/A;{}", "Lp/B<".repeat(100_000), ">;".repeat(100_000));
        let nested = std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(move || field(&deep).is_none());
        assert!(nested.expect("thread").join().expect("no overflow"));
        assert!(field(&format!("{}I", "[".repeat(256))).is_none());
        let nested = |levels: usize| format!("{}Lp/A;{}", "Lp/B<".repeat(levels), ">;".repeat(levels));
        assert!(field(&nested(64)).is_some() && field(&nested(65)).is_none());
        let arrays = format!("{}[I{}", "Lp/B<[".repeat(64), ">;".repeat(64));
        assert!(field(&arrays).is_some());
        let wide = format!("{}{}I{}", "Lp/B<".repeat(2), "[".repeat(255), ">;".repeat(2));
        assert!(field(&wide).is_some());
        let mixed = format!("{}I{}", format!("Lp/B<{}", "[".repeat(255)).repeat(2), ">;".repeat(2));
        assert!(field(&mixed).is_none());
        assert!(class("<T").is_none() && class("<T:Lp/A;").is_none() && field("Lp/A<").is_none());
    }
}
