//! The brackets, braces and stars of picomatch's `parse`.
use super::super::chars;
use super::{ONE_CHAR, Parser, Token};
use std::fmt::Write as _;

const POSIX_CLASSES: [(&str, &str); 14] = [
    ("alnum", "a-zA-Z0-9"),
    ("alpha", "a-zA-Z"),
    ("ascii", "\\x00-\\x7F"),
    ("blank", " \\t"),
    ("cntrl", "\\x00-\\x1F\\x7F"),
    ("digit", "0-9"),
    ("graph", "\\x21-\\x7E"),
    ("lower", "a-z"),
    ("print", "\\x20-\\x7E "),
    ("punct", "\\-!\"#$%&'()\\*+,./:;<=>?@[\\]^_`{|}~"),
    ("space", " \\t\\r\\n\\v\\f"),
    ("upper", "A-Z"),
    ("word", "A-Za-z0-9_"),
    ("xdigit", "A-Fa-f0-9"),
];

impl Parser {
    pub fn in_bracket(&mut self, mut value: String) {
        if value == ":" {
            let inner: String = self.prev().value.chars().skip(1).collect();
            if inner.contains('[') {
                self.prev_mut().posix = true;
                if inner.contains(':') {
                    let prev_value = self.prev().value.clone();
                    let idx = prev_value.rfind('[').unwrap_or(0);
                    let pre = &prev_value[..idx];
                    let rest = prev_value.get(idx + 2..).unwrap_or("");
                    if let Some((_, posix)) = POSIX_CLASSES.iter().find(|(name, _)| *name == rest) {
                        self.prev_mut().value = format!("{pre}{posix}");
                        self.backtrack = true;
                        self.advance();
                        let first = self.tokens.get(1) == Some(&self.prev);
                        if self.arena[0].output.as_deref().unwrap_or("").is_empty() && first {
                            self.arena[0].output = Some(ONE_CHAR.to_string());
                        }
                        return;
                    }
                }
            }
        }
        let next = self.peek(1);
        if (value == "[" && next != Some(':')) || (value == "-" && next == Some(']')) {
            value = format!("\\{value}");
        }
        let prev_value = self.prev().value.clone();
        if value == "]" && (prev_value == "[" || prev_value == "[^") {
            value = format!("\\{value}");
        }
        if self.opts.posix && value == "!" && prev_value == "[" {
            value = "^".to_string();
        }
        self.prev_mut().value.push_str(&value);
        self.append_text(&value);
    }

    pub fn open_bracket(&mut self) {
        let mut value = "[".to_string();
        if self.remaining().contains(']') {
            self.increment("brackets");
        } else {
            value = "\\[".to_string();
        }
        self.push(Token::new("bracket", &value, None));
    }

    pub fn close_bracket(&mut self) {
        if self.prev().kind == "bracket" && self.prev().value.chars().count() == 1 {
            self.push(Token::new("text", "]", Some("\\]")));
            return;
        }
        if self.brackets == 0 {
            self.push(Token::new("text", "]", Some("\\]")));
            return;
        }
        self.decrement("brackets");
        let prev_value: String = self.prev().value.chars().skip(1).collect();
        let mut value = "]".to_string();
        if !self.prev().posix && prev_value.starts_with('^') && !prev_value.contains('/') {
            value = "/]".to_string();
        }
        self.prev_mut().value.push_str(&value);
        self.append_text(&value);
        if chars::has_regex_chars(&prev_value) {
            return;
        }
        let full = self.prev().value.clone();
        let escaped = chars::escape_regex(&full);
        chars::cut(&mut self.output, full.encode_utf16().count());
        let both = format!("(?:{escaped}|{full})");
        self.prev_mut().value.clone_from(&both);
        self.output.push_str(&both);
    }

    pub fn open_brace(&mut self) {
        self.increment("braces");
        let mut open = Token::new("brace", "{", Some("("));
        open.output_index = self.output.encode_utf16().count();
        open.tokens_index = self.tokens.len();
        let id = self.push(open);
        self.brace_stack.push(id);
    }

    pub fn close_brace(&mut self) -> Option<()> {
        let Some(&brace) = self.brace_stack.last() else {
            self.push(Token::new("text", "}", Some("}")));
            return Some(());
        };
        let mut output = ")".to_string();
        let mut value = "}".to_string();
        if self.arena[brace].dots {
            let mut range = Vec::new();
            while let Some(id) = self.tokens.pop() {
                if self.arena[id].kind == "brace" {
                    break;
                }
                if self.arena[id].kind != "dots" {
                    range.push(self.arena[id].value.clone());
                }
            }
            range.reverse();
            output = expand_range(range)?;
            self.backtrack = true;
        }
        if !self.arena[brace].comma && !self.arena[brace].dots {
            let index = self.arena[brace].output_index;
            let mut out = chars::head(&self.output, index);
            let from = self.arena[brace].tokens_index;
            let open = &mut self.arena[brace];
            open.value = "\\{".to_string();
            open.output = Some("\\{".to_string());
            value = "\\}".to_string();
            output = "\\}".to_string();
            for &id in self.tokens.get(from..).unwrap_or(&[]) {
                let token = &self.arena[id];
                match &token.output {
                    Some(text) if !text.is_empty() => out.push_str(text),
                    _ => out.push_str(&token.value),
                }
            }
            self.output = out;
        }
        self.push(Token::new("brace", &value, Some(&output)));
        self.decrement("braces");
        self.brace_stack.pop();
        Some(())
    }

    pub fn star_symbol(&mut self) -> Option<()> {
        if self.prev().kind == "globstar" || self.prev().star {
            let star = self.star.clone();
            let prev = self.prev_mut();
            prev.kind = "star";
            prev.star = true;
            prev.value.push('*');
            prev.output = Some(star);
            self.backtrack = true;
            return Some(());
        }
        let mut rest = self.remaining();
        if rest.starts_with('(') && !rest[1..].starts_with('?') && rest.len() > 1 {
            self.extglob_open("star", '*');
            return Some(());
        }
        if self.prev().kind == "star" {
            return self.double_star(rest);
        }
        let token = Token::new("star", "*", Some(&self.star.clone()));
        let prev_kind = self.prev().kind;
        if self.index == self.start || prev_kind == "slash" || prev_kind == "dot" {
            self.star_output_for_segment();
        }
        rest.clear();
        self.push(token);
        Some(())
    }

    fn double_star(&mut self, mut rest: String) -> Option<()> {
        let prior = self.prev().prev;
        let before = self.arena[prior].prev;
        let prior_kind = self.arena[prior].kind;
        let is_start = prior_kind == "slash" || prior_kind == "bos";
        let after_star = prior != 0 && matches!(self.arena[before].kind, "star" | "globstar");
        let is_brace = self.braces > 0 && (prior_kind == "comma" || prior_kind == "brace");
        let is_extglob = !self.extglobs.is_empty() && (prior_kind == "pipe" || prior_kind == "paren");
        if !is_start && prior_kind != "paren" && !is_brace && !is_extglob {
            self.push(Token::new("star", "*", Some("")));
            return Some(());
        }
        while rest.starts_with("/**") {
            let after = self.input.get((self.index + 4) as usize).copied();
            if after.is_some_and(|after| after != '/') {
                break;
            }
            rest = rest[3..].to_string();
            self.index += 3;
        }
        let negate_open = self.extglobs.iter().any(|extglob| extglob.kind == "negate");
        let is_end = self.eos() || (self.parens > 0 && rest == ")".repeat(self.parens as usize) && !negate_open);
        let globstar = chars::globstar(self.opts.dot);
        if prior_kind == "bos" && self.eos() {
            let prev = self.prev_mut();
            prev.kind = "globstar";
            prev.value.push('*');
            prev.output = Some(globstar.clone());
            self.output = globstar;
            return Some(());
        }
        let prior_prev_kind = self.arena[self.arena[prior].prev].kind;
        let prior_output = self.arena[prior].output.clone().unwrap_or_default();
        let prev_output = self.prev().output.clone().unwrap_or_default();
        if prior_kind == "slash" && prior_prev_kind != "bos" && !after_star && is_end {
            chars::cut(
                &mut self.output,
                (prior_output.clone() + &prev_output).encode_utf16().count(),
            );
            self.arena[prior].output = Some(format!("(?:{prior_output}"));
            let output = format!("{globstar}|$)");
            let prev = self.prev_mut();
            prev.kind = "globstar";
            prev.output = Some(output.clone());
            prev.value.push('*');
            let _ = write!(self.output, "(?:{prior_output}{output}");
            return Some(());
        }
        if prior_kind == "slash" && prior_prev_kind != "bos" && rest.starts_with('/') {
            let end = if rest.chars().nth(1).is_some() { "|$" } else { "" };
            chars::cut(
                &mut self.output,
                (prior_output.clone() + &prev_output).encode_utf16().count(),
            );
            self.arena[prior].output = Some(format!("(?:{prior_output}"));
            let output = format!("{globstar}\\/|\\/{end})");
            let prev = self.prev_mut();
            prev.kind = "globstar";
            prev.output = Some(output.clone());
            prev.value.push('*');
            let _ = write!(self.output, "(?:{prior_output}{output}");
            self.advance();
            self.push(Token::new("slash", "/", Some("")));
            return Some(());
        }
        if prior_kind == "bos" && rest.starts_with('/') {
            let output = format!("(?:^|\\/|{globstar}\\/)");
            let prev = self.prev_mut();
            prev.kind = "globstar";
            prev.value.push('*');
            prev.output = Some(output.clone());
            self.output = output;
            self.advance();
            self.push(Token::new("slash", "/", Some("")));
            return Some(());
        }
        chars::cut(&mut self.output, prev_output.encode_utf16().count());
        let prev = self.prev_mut();
        prev.kind = "globstar";
        prev.output = Some(globstar.clone());
        prev.value.push('*');
        self.output.push_str(&globstar);
        Some(())
    }
}

/// `expandRange` with picomatch's sort, for ranges this port can check the way `new RegExp` would.
fn expand_range(mut args: Vec<String>) -> Option<String> {
    args.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let simple = args.len() == 2
        && args
            .iter()
            .all(|arg| arg.chars().count() == 1 && arg.chars().all(|c| c.is_ascii_alphanumeric()));
    simple.then(|| format!("[{}]", args.join("-")))
}
