use super::{Kind, Layout, NEWLINE, Token};
use crate::source_text::Language;

struct Rules {
    restricted: &'static str,
    statement_words: &'static str,
    operand_ends: &'static str,
    continuation: &'static str,
    tagged_templates: bool,
    headers: &'static str,
    empty_bodies: &'static str,
}

const JAVASCRIPT: Rules = Rules {
    restricted: "return break continue throw yield async",
    statement_words: "if else for while do switch case default try catch finally function class const let var new \
                      typeof void delete in instanceof extends implements import export await",
    operand_ends: ") ] } ++ --",
    continuation: "( [ { ) ] } . ?. , = + - * / % ** < > <= >= == != === !== && || ?? ? : & | ^ << >> >>> += -= *= \
                   /= %= **= <<= >>= >>>= &= |= ^= &&= ||= ??= => in instanceof as satisfies of else catch finally \
                   extends implements",
    tagged_templates: true,
    headers: "if for while with",
    empty_bodies: "else do",
};
const KOTLIN: Rules = Rules {
    restricted: "return break continue",
    statement_words: "if else for while do when try catch finally fun class object interface val var import package \
                      in is as typealias throw",
    operand_ends: ") ] } ++ -- !! ?",
    continuation: ". ?. :: ?: && || as : = -> else catch finally by where ) ] } ,",
    tagged_templates: false,
    headers: "if for while when catch",
    empty_bodies: "else do",
};
const GO: Rules = Rules {
    restricted: "return break continue fallthrough",
    statement_words: "case chan const default defer else for func go goto if import interface map package range \
                      select struct switch type var",
    operand_ends: ") ] } ++ --",
    continuation: "",
    tagged_templates: false,
    headers: "",
    empty_bodies: "",
};

fn listed(list: &str, text: &str) -> bool {
    list.split(' ').any(|word| !word.is_empty() && word == text)
}

struct Statements {
    layout: Layout,
    parens: Vec<bool>,
    rules: &'static Rules,
}

impl Statements {
    fn ends_expression(&self, token: &Token) -> bool {
        match token.kind {
            Kind::Word => {
                !listed(self.rules.statement_words, &token.text) && !listed(self.rules.restricted, &token.text)
            }
            Kind::Op => listed(self.rules.operand_ends, &token.text) && !token.header_close,
            Kind::Continuation => false,
            _ => true,
        }
    }

    fn continues(&self, token: &Token) -> bool {
        if token.template {
            return self.rules.tagged_templates;
        }
        matches!(token.kind, Kind::Op | Kind::Word) && listed(self.rules.continuation, &token.text)
    }

    fn ends_statement(&self, previous: &Token, next: Option<&Token>) -> bool {
        if previous.kind == Kind::Word && listed(self.rules.restricted, &previous.text) {
            return true;
        }
        if !self.ends_expression(previous) {
            return false;
        }
        next.is_none_or(|token| token.is_op(&["++", "--"]) || !self.continues(token))
    }

    fn is_empty_body(&self) -> bool {
        self.layout.previous.as_ref().is_some_and(|previous| {
            previous.header_close
                || (previous.kind == Kind::Word && listed(self.rules.empty_bodies, &previous.text))
                || previous.is_op(&[":"])
        })
    }

    fn semicolon(&mut self, token: &Token) {
        if !self.parens.is_empty() || self.is_empty_body() {
            self.layout.out.push(token.clone());
            return;
        }
        if self
            .layout
            .previous
            .as_ref()
            .is_some_and(|previous| !previous.is_op(&[";", "{"]))
        {
            self.layout.newline(token.line, false);
        }
    }

    fn end_before_brace(&mut self) {
        let Some(index) = self.layout.out.iter().rposition(|token| token.kind != Kind::Comment) else {
            return;
        };
        let last = &self.layout.out[index];
        if last.text == NEWLINE || last.is_op(&["{"]) {
            return;
        }
        let newline = Token::new(Kind::Layout, NEWLINE.to_string(), last.line);
        self.layout.out.insert(index + 1, newline);
    }

    fn add(&mut self, token: &Token) {
        if token.is_op(&[";"]) {
            self.semicolon(token);
            return;
        }
        if token.is_op(&["}"]) {
            self.end_before_brace();
        }
        self.layout.out.push(token.clone());
    }

    fn tracked(&mut self, mut token: Token) -> Token {
        if token.is_op(&["(", "["]) {
            let header =
                token.text == "("
                    && self.layout.previous.as_ref().is_some_and(|previous| {
                        previous.kind == Kind::Word && listed(self.rules.headers, &previous.text)
                    });
            self.parens.push(header);
        } else if token.is_op(&[")", "]"]) && self.parens.pop() == Some(true) {
            token.header_close = true;
        }
        token
    }

    fn ends_after_previous(&self, next: Option<&Token>) -> Option<usize> {
        let previous = self.layout.previous.as_ref().filter(|_| self.parens.is_empty())?;
        self.ends_statement(previous, next).then_some(previous.line)
    }

    fn place(&mut self, token: Token) {
        if token.kind == Kind::Comment {
            self.layout.pending.push(token);
            return;
        }
        if self.layout.starts_new_line(&token)
            && let Some(line) = self.ends_after_previous(Some(&token))
        {
            self.layout.newline(line, false);
        }
        self.layout.flush_comments();
        self.add(&token);
        self.layout.previous = Some(self.tracked(token));
    }
}

pub fn layout(tokens: Vec<Token>, language: Language) -> Vec<Token> {
    let rules = match language {
        Language::Kotlin => &KOTLIN,
        Language::Go => &GO,
        _ => &JAVASCRIPT,
    };
    let mut state = Statements {
        layout: Layout::default(),
        parens: Vec::new(),
        rules,
    };
    for token in tokens {
        state.place(token);
    }
    if let Some(line) = state.ends_after_previous(None) {
        state.layout.newline(line, false);
    }
    state.layout.flush_comments();
    state.layout.out
}
