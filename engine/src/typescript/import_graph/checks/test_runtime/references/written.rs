//! The modules named in a text that does not parse, read from its tokens. The compiler's parser goes on after a syntax
//! error, so a broken test still counts as one that imports what it imports.
use super::Reference;
use crate::typescript::import_scan::identifiers::{AS, EXPORT, FROM, IMPORT, REQUIRE, TYPE, is_keyword};
use crate::typescript::import_scan::scanner::{
    ASTERISK, CLOSE_BRACE, CLOSE_BRACKET, CLOSE_PAREN, COMMA, DOT, END_OF_FILE, EQUALS, IDENTIFIER, Kind, LESS_THAN,
    NO_SUBSTITUTION_TEMPLATE, NUMERIC_LITERAL, OPEN_BRACE, OPEN_PAREN, PRIVATE_IDENTIFIER, SLASH, SLASH_EQUALS,
    STRING_LITERAL, Scanner, TEMPLATE_HEAD, TEMPLATE_TAIL,
};

struct Token {
    kind: Kind,
    /// The name of a word, or the value of a string.
    value: Vec<u16>,
}

/// The words before a `/` that starts a regular expression.
const BEFORE_VALUE: [&str; 14] = [
    "return",
    "typeof",
    "case",
    "in",
    "of",
    "delete",
    "void",
    "throw",
    "new",
    "else",
    "do",
    "instanceof",
    "await",
    "yield",
];

impl Token {
    fn is_word(&self) -> bool {
        self.kind == IDENTIFIER || is_keyword(self.kind)
    }

    fn says(&self, words: &[&str]) -> bool {
        self.is_word()
            && words
                .iter()
                .any(|word| self.value.iter().copied().eq(word.encode_utf16()))
    }

    /// Whether a `/` after this token divides, or closes a tag, and does not start a regular expression.
    fn ends_value(&self) -> bool {
        match self.kind {
            NUMERIC_LITERAL..=NO_SUBSTITUTION_TEMPLATE | TEMPLATE_TAIL | PRIVATE_IDENTIFIER => true,
            CLOSE_BRACE | CLOSE_PAREN | CLOSE_BRACKET | LESS_THAN => true,
            _ => self.is_word() && !self.says(&BEFORE_VALUE),
        }
    }
}

/// The tokens of the text, with those inside the `${}` of a template between the parts of the template.
fn tokens(text: &[u16]) -> Vec<Token> {
    let mut scanner = Scanner::new(text);
    let mut tokens: Vec<Token> = Vec::new();
    let mut in_template = Vec::new();
    loop {
        let mut kind = scanner.scan();
        match kind {
            END_OF_FILE => return tokens,
            SLASH | SLASH_EQUALS if !tokens.last().is_some_and(Token::ends_value) => kind = scanner.rescan_slash(),
            TEMPLATE_HEAD => in_template.push(true),
            OPEN_BRACE => in_template.push(false),
            CLOSE_BRACE if in_template.pop() == Some(true) => {
                kind = scanner.rescan_template();
                if kind != TEMPLATE_TAIL {
                    in_template.push(true);
                }
            }
            _ => {}
        }
        tokens.push(Token {
            kind,
            value: scanner.state.value.clone(),
        });
    }
}

/// `{ type A }` and `{ type A as B }` name types, `{ type }` and `{ type as B }` a value called `type`.
fn is_type_member(member: &[Token]) -> bool {
    member.first().is_some_and(|first| first.kind == TYPE) && matches!(member.len(), 2 | 4)
}

/// The tokens after one place in the text, taken one after the other.
#[derive(Clone, Copy)]
struct Rest<'t>(&'t [Token]);

impl<'t> Rest<'t> {
    fn kind(&self, at: usize) -> Option<Kind> {
        self.0.get(at).map(|token| token.kind)
    }

    fn take_if(&mut self, is_wanted: impl FnOnce(&Token) -> bool) -> Option<&'t Token> {
        let (first, rest) = self.0.split_first()?;
        is_wanted(first).then(|| {
            self.0 = rest;
            first
        })
    }

    fn take(&mut self, kind: Kind) -> Option<&'t Token> {
        self.take_if(|token| token.kind == kind)
    }

    /// The `type` of a whole statement, not a binding of that name.
    fn take_type(&mut self) -> bool {
        let names_types = match self.kind(1) {
            Some(FROM) => self.kind(2) == Some(FROM),
            Some(ASTERISK | OPEN_BRACE) => true,
            _ => self.0.get(1).is_some_and(Token::is_word),
        };
        names_types && self.take(TYPE).is_some()
    }

    /// What `{...}` or `* as name` binds: whether it is empty, and whether it holds a value.
    fn take_bindings(&mut self) -> Option<(bool, bool)> {
        if self.take(ASTERISK).is_some() {
            if self.take(AS).is_some() {
                self.take_if(|token| token.is_word() || token.kind == STRING_LITERAL)?;
            }
            return Some((false, true));
        }
        self.take(OPEN_BRACE)?;
        let tokens = self.0;
        // Without its `}` the list ends at the module, and a new statement starts another list.
        let is_end = |at: &usize| match tokens[*at].kind {
            CLOSE_BRACE | IMPORT | EXPORT => true,
            FROM => tokens.get(at + 1).is_some_and(|next| next.kind == STRING_LITERAL),
            _ => false,
        };
        let end = (0..tokens.len()).find(is_end)?;
        let (inside, rest) = tokens.split_at(end);
        self.0 = rest;
        self.take(CLOSE_BRACE);
        let mut members = inside
            .split(|token| token.kind == COMMA)
            .filter(|member| !member.is_empty());
        Some((inside.is_empty(), members.any(|member| !is_type_member(member))))
    }

    fn module(&mut self) -> Option<&'t Token> {
        self.take(FROM)?;
        self.take(STRING_LITERAL)
    }

    /// What follows `import`: the module and whether it is there when the file runs.
    fn import(mut self) -> Option<(&'t Token, bool)> {
        if let Some(module) = self.take(STRING_LITERAL) {
            return Some((module, true));
        }
        let of_types = self.take_type();
        let default = self.take_if(Token::is_word).is_some();
        if default && self.take(EQUALS).is_some() {
            self.take(REQUIRE)?;
            self.take(OPEN_PAREN)?;
            return Some((self.take(STRING_LITERAL)?, !of_types));
        }
        if default && self.take(COMMA).is_none() {
            return Some((self.module()?, !of_types));
        }
        let (is_empty, has_value) = self.take_bindings()?;
        Some((self.module()?, !of_types && (default || is_empty || has_value)))
    }

    /// What follows `export`.
    fn export(mut self) -> Option<(&'t Token, bool)> {
        let of_types = matches!(self.kind(1), Some(ASTERISK | OPEN_BRACE)) && self.take(TYPE).is_some();
        let (_, has_value) = self.take_bindings()?;
        Some((self.module()?, !of_types && has_value))
    }

    /// The first argument of `import(` or `require(`, and what follows it.
    fn argument(mut self) -> Option<(&'t Token, Rest<'t>)> {
        self.take(OPEN_PAREN)?;
        let is_text = |token: &Token| matches!(token.kind, STRING_LITERAL | NO_SUBSTITUTION_TEMPLATE);
        Some((self.take_if(is_text)?, self))
    }
}

/// `typeof import('a')` and `import('a').B`: a promise has no other members than these.
fn is_import_type(before: Option<&Token>, mut after: Rest) -> bool {
    let of_promise = |token: &Token| token.says(&["then", "catch", "finally"]);
    before.is_some_and(|token| token.says(&["typeof"]))
        || after.take(CLOSE_PAREN).is_some() && after.take(DOT).is_some() && !after.0.first().is_some_and(of_promise)
}

fn reference(module: &Token, runtime: bool, dynamic: bool) -> Option<Reference> {
    Some(Reference {
        specifier: String::from_utf16(&module.value).ok()?,
        runtime,
        dynamic,
    })
}

pub fn written(text: &str) -> Vec<Reference> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let tokens = tokens(&units);
    let named = |(at, token): (usize, &Token)| {
        let before = at.checked_sub(1).map(|before| &tokens[before]);
        let rest = Rest(&tokens[at + 1..]);
        if before.is_some_and(|token| token.kind == DOT) {
            return None;
        }
        match token.kind {
            IMPORT => {
                if let Some((module, after)) = rest.argument() {
                    let dynamic = module.kind == STRING_LITERAL && after.kind(0) == Some(CLOSE_PAREN);
                    let is_type = is_import_type(before, after);
                    return (!is_type).then(|| reference(module, true, dynamic))?;
                }
                let (module, runtime) = rest.import()?;
                reference(module, runtime, false)
            }
            EXPORT => {
                let (module, runtime) = rest.export()?;
                reference(module, runtime, false)
            }
            // `import a = require('b')` is a form of `import`.
            REQUIRE if !is_import_equals(&tokens[..at]) => reference(rest.argument()?.0, true, false),
            _ => None,
        }
    };
    tokens.iter().enumerate().filter_map(named).collect()
}

fn is_import_equals(before: &[Token]) -> bool {
    match before {
        [.., import, name, equals] if equals.kind == EQUALS && name.is_word() => {
            import.kind == IMPORT || import.kind == TYPE && before.len() > 3 && before[before.len() - 4].kind == IMPORT
        }
        _ => false,
    }
}
