//! The single-character symbols of picomatch's `parse`: parentheses, slashes, dots, `?`, `!`, `+` and plain text.
use super::extglob::close_kind;
use super::{NO_DOT, NO_DOT_SLASH, NO_DOTS_SLASH, ONE_CHAR, Parser, QMARK, QMARK_NO_DOT, Token};

impl Parser {
    pub(super) fn symbol(&mut self, value: String) -> Option<()> {
        match value.as_str() {
            "(" => {
                self.increment("parens");
                self.push(Token::new("paren", "(", None));
            }
            ")" => self.close_paren()?,
            "[" => self.open_bracket(),
            "]" => self.close_bracket(),
            "{" => self.open_brace(),
            "}" => self.close_brace()?,
            "|" => {
                if let Some(extglob) = self.extglobs.last_mut() {
                    extglob.conditions += 1;
                }
                self.push(Token::new("text", "|", None));
            }
            "," => {
                let mut output = ",";
                if let Some(&brace) = self.brace_stack.last()
                    && self.stack.last() == Some(&"braces")
                {
                    self.arena[brace].comma = true;
                    output = "|";
                }
                self.push(Token::new("comma", ",", Some(output)));
            }
            "/" => self.slash(),
            "." => self.dot(),
            "?" => self.question(),
            "!" if self.exclamation() => {}
            "!" => self.plain(value),
            "+" => self.plus(),
            "@" => {
                if self.peek(1) == Some('(') && self.peek(2) != Some('?') {
                    let mut token = Token::new("at", "@", Some(""));
                    token.extglob = true;
                    self.push(token);
                } else {
                    self.push(Token::new("text", "@", None));
                }
            }
            "*" => self.star_symbol()?,
            _ => self.plain(value),
        }
        Some(())
    }

    fn plain(&mut self, mut value: String) {
        if value == "$" || value == "^" {
            value = format!("\\{value}");
        }
        let rest = self.remaining();
        let run: String = rest
            .chars()
            .take_while(|char| !"@![].,$*+?^{}()|\\/".contains(*char))
            .collect();
        if !run.is_empty() {
            value.push_str(&run);
            self.index += run.chars().count() as isize;
        }
        self.push(Token::new("text", &value, None));
    }

    pub fn close_paren(&mut self) -> Option<()> {
        if let Some(extglob) = self.extglobs.last()
            && self.parens == extglob.parens + 1
        {
            let extglob = self.extglobs.pop()?;
            return close_kind(self, &extglob);
        }
        let output = if self.parens != 0 { ")" } else { "\\)" };
        self.push(Token::new("paren", ")", Some(output)));
        self.decrement("parens");
        Some(())
    }

    fn slash(&mut self) {
        if self.prev().kind == "dot" && self.index == self.start + 1 {
            self.start = self.index + 1;
            self.output.clear();
            self.tokens.pop();
            self.prev = 0;
            return;
        }
        self.push(Token::new("slash", "/", Some("\\/")));
    }

    fn dot(&mut self) {
        if self.braces > 0 && self.prev().kind == "dot" {
            if self.prev().value == "." {
                self.prev_mut().output = Some("\\.".to_string());
            }
            let brace = *self.brace_stack.last().expect("open brace");
            let prev = self.prev_mut();
            prev.kind = "dots";
            prev.output.get_or_insert_with(String::new).push('.');
            prev.value.push('.');
            self.arena[brace].dots = true;
            return;
        }
        if self.braces + self.parens == 0 && self.prev().kind != "bos" && self.prev().kind != "slash" {
            self.push(Token::new("text", ".", Some("\\.")));
            return;
        }
        self.push(Token::new("dot", ".", Some("\\.")));
    }

    fn question(&mut self) {
        let is_group = self.prev().value == "(";
        if !is_group && self.peek(1) == Some('(') && self.peek(2) != Some('?') {
            self.extglob_open("qmark", '?');
            return;
        }
        if self.prev().kind == "paren" {
            let next = self.peek(1);
            let rest = self.remaining();
            let mut output = "?".to_string();
            let lone_paren = self.prev().value == "(" && !next.is_some_and(|next| "!=<:".contains(next));
            if lone_paren || (next == Some('<') && !named_or_look(&rest)) {
                output = "\\?".to_string();
            }
            self.push(Token::new("text", "?", Some(&output)));
            return;
        }
        if !self.opts.dot && (self.prev().kind == "slash" || self.prev().kind == "bos") {
            self.push(Token::new("qmark", "?", Some(QMARK_NO_DOT)));
            return;
        }
        self.push(Token::new("qmark", "?", Some(QMARK)));
    }

    fn exclamation(&mut self) -> bool {
        if self.peek(1) == Some('(') && (self.peek(2) != Some('?') || !self.peek(3).is_some_and(|c| "!=<:".contains(c)))
        {
            self.extglob_open("negate", '!');
            return true;
        }
        if self.index == 0 {
            self.negate();
            return true;
        }
        false
    }

    fn plus(&mut self) {
        if self.peek(1) == Some('(') && self.peek(2) != Some('?') {
            self.extglob_open("plus", '+');
            return;
        }
        if self.prev().value == "(" {
            self.push(Token::new("plus", "+", Some("\\+")));
            return;
        }
        let prev_kind = self.prev().kind;
        if matches!(prev_kind, "bracket" | "paren" | "brace") || self.parens > 0 {
            self.push(Token::new("plus", "+", None));
            return;
        }
        self.push(Token::new("plus", "\\+", None));
    }

    pub fn star_output_for_segment(&mut self) {
        let prev_kind = self.prev().kind;
        let addition = if prev_kind == "dot" {
            NO_DOT_SLASH
        } else if self.opts.dot {
            NO_DOTS_SLASH
        } else {
            NO_DOT
        };
        let mut addition = addition.to_string();
        if self.peek(1) != Some('*') {
            addition.push_str(ONE_CHAR);
        }
        self.output.push_str(&addition);
        self.prev_mut()
            .output
            .get_or_insert_with(String::new)
            .push_str(&addition);
    }
}
/// `/<([!=]|\w+>)/.test(rest)`.
fn named_or_look(rest: &str) -> bool {
    let chars: Vec<char> = rest.chars().collect();
    chars.iter().enumerate().any(|(at, char)| {
        if *char != '<' {
            return false;
        }
        if matches!(chars.get(at + 1), Some('!' | '=')) {
            return true;
        }
        let word = chars[at + 1..]
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric() || **c == '_')
            .count();
        word > 0 && chars.get(at + 1 + word) == Some(&'>')
    })
}
