//! How unbash groups the words of `shell` into commands, and the order knip's `walkCommands` visits them in: lists
//! joined by `&&`, `||`, `|`, `;`, `&` and line breaks, pipelines negated with `!`, `if`/`elif`/`else`, `for`, `while`
//! and `until` blocks (condition, then body; a `for` word list is not walked), `[[ … ]]` tests and `case` blocks (no
//! commands walked), each block with trailing file redirections, nested at most 64 deep, `( … )` subshells and
//! `{ …; }` groups (body in order), and function definitions (see `function`). Every other compound command, empty
//! block, or reserved word out of place is refused.
use super::shell::{Command, Token, is_name, simple_command, tokens};

mod clauses;
mod function;

/// What knip reads of a script: its commands in walk order and the names (as written) of the functions defined by
/// whole top-level statements.
pub struct Script {
    pub commands: Vec<Command>,
    pub functions: Vec<String>,
}

/// The commands and function names of `script`, or `None` when the script is outside the supported syntax.
pub fn parse(script: &str) -> Option<Script> {
    let tokens = tokens(script)?;
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        commands: Vec::new(),
        depth: 0,
        functions: Vec::new(),
        defined: None,
    };
    parser.list(&[])?;
    (parser.at == tokens.len()).then_some(Script {
        commands: parser.commands,
        functions: parser.functions,
    })
}

/// Far below unbash's nesting limit (256), past which its tree is no longer a plain walk.
const MAX_DEPTH: usize = 64;

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    commands: Vec<Command>,
    depth: usize,
    functions: Vec<String>,
    /// The last function definition read: its first token, the token after it, and its name.
    defined: Option<(usize, usize, String)>,
}

impl Parser<'_> {
    fn peek_word(&self) -> Option<&str> {
        match self.tokens.get(self.at) {
            Some(Token::Word(word)) => Some(word.text.as_str()),
            _ => None,
        }
    }

    fn peek_operator(&self) -> Option<&'static str> {
        match self.tokens.get(self.at) {
            Some(Token::Operator(operator)) => Some(operator),
            _ => None,
        }
    }

    fn skip_newlines(&mut self) {
        while self.peek_operator() == Some("\n") {
            self.at += 1;
        }
    }

    fn expect(&mut self, keyword: &str) -> Option<()> {
        (self.peek_word() == Some(keyword)).then(|| self.at += 1)
    }

    /// A list of one or more and-or lists ending before one of `terminators` in command position, or at the end.
    fn list(&mut self, terminators: &[&str]) -> Option<()> {
        let mut count = 0;
        loop {
            self.skip_newlines();
            if self.at == self.tokens.len() || self.at_terminator(terminators) {
                break;
            }
            let start = self.at;
            self.and_or()?;
            if let Some((from, to, name)) = self.defined.take()
                && terminators.is_empty()
                && from == start
                && to == self.at
            {
                self.functions.push(name);
            }
            count += 1;
            match self.peek_operator() {
                Some(";;" | ";&" | ";;&") if terminators.contains(&"esac") => break,
                Some(";" | "&") => {
                    self.at += 1;
                    let next = self.peek_operator().filter(|operator| !matches!(*operator, "\n" | "("));
                    if next.is_some() && !self.at_terminator(terminators) {
                        return None;
                    }
                }
                Some("\n") => {}
                Some(")") if terminators.contains(&")") => break,
                None if self.at == self.tokens.len() => break,
                _ => return None,
            }
        }
        (count > 0 || terminators.is_empty() || terminators.contains(&"esac")).then_some(())
    }

    fn at_terminator(&self, terminators: &[&str]) -> bool {
        let word = self.peek_word().is_some_and(|word| terminators.contains(&word));
        let case_end = matches!(self.peek_operator(), Some(";;" | ";&" | ";;&")) && terminators.contains(&"esac");
        word || case_end || self.peek_operator() == Some(")") && terminators.contains(&")")
    }

    fn and_or(&mut self) -> Option<()> {
        loop {
            self.pipeline()?;
            if !matches!(self.peek_operator(), Some("&&" | "||")) {
                return Some(());
            }
            self.at += 1;
            self.skip_newlines();
        }
    }

    fn pipeline(&mut self) -> Option<()> {
        while self.peek_word() == Some("!") {
            self.at += 1;
        }
        loop {
            self.command()?;
            if self.peek_operator() != Some("|") {
                return Some(());
            }
            self.at += 1;
            self.skip_newlines();
        }
    }

    fn command(&mut self) -> Option<()> {
        let function = self.peek_word() == Some("function") || self.function_parens();
        if function
            || matches!(
                self.peek_word(),
                Some("if" | "for" | "while" | "until" | "case" | "[[" | "{")
            )
            || matches!(self.tokens.get(self.at), Some(Token::Operator("(") | Token::Arithmetic))
        {
            if self.depth == MAX_DEPTH {
                return None;
            }
            self.depth += 1;
            let compound = if function { self.function() } else { self.compound() };
            self.depth -= 1;
            return compound;
        }
        if !matches!(self.tokens.get(self.at), Some(Token::Word(_) | Token::Redirect)) {
            return None;
        }
        let (command, next) = simple_command(self.tokens, self.at)?;
        self.commands.push(command);
        self.at = next;
        Some(())
    }

    fn compound(&mut self) -> Option<()> {
        match self.peek_word() {
            Some("if") => self.if_clause()?,
            Some("for") => self.for_clause()?,
            Some("while" | "until") => self.while_clause()?,
            Some("case") => self.case_clause()?,
            Some("{") => self.group("}")?,
            Some("[[") => self.test()?,
            _ if matches!(self.tokens.get(self.at), Some(Token::Arithmetic)) => self.at += 1,
            _ => self.group(")")?,
        }
        while let Some(Token::Redirect) = self.tokens.get(self.at) {
            self.at += 1;
        }
        Some(())
    }

    fn if_clause(&mut self) -> Option<()> {
        self.at += 1;
        loop {
            self.list(&["then"])?;
            self.expect("then")?;
            self.list(&["elif", "else", "fi"])?;
            if self.expect("elif").is_none() {
                break;
            }
        }
        if self.expect("else").is_some() {
            self.list(&["fi"])?;
        }
        self.expect("fi")
    }

    fn for_clause(&mut self) -> Option<()> {
        self.at += 1;
        if let Some(Token::ForHeader) = self.tokens.get(self.at) {
            return self.arithmetic_for();
        }
        self.peek_word().filter(|name| is_name(name))?;
        self.at += 1;
        self.skip_newlines();
        if self.expect("in").is_some() {
            while self.peek_word().is_some() {
                self.at += 1;
            }
        }
        if self.peek_operator() == Some(";") {
            self.at += 1;
        }
        self.skip_newlines();
        self.body()
    }

    /// `for (( …; …; … )) [;] do list done`: knip walks no command of it, so the body is read and dropped.
    fn arithmetic_for(&mut self) -> Option<()> {
        let walked = self.commands.len();
        self.at += 1;
        if self.peek_operator() == Some(";") {
            self.at += 1;
        }
        self.skip_newlines();
        self.body()?;
        self.commands.truncate(walked);
        Some(())
    }

    fn while_clause(&mut self) -> Option<()> {
        self.at += 1;
        self.list(&["do"])?;
        self.body()
    }

    /// `{ list; }` or `( list )`, opened at the current token and closed by `close`.
    fn group(&mut self, close: &str) -> Option<()> {
        self.at += 1;
        self.list(&[close])?;
        let closed = match self.tokens.get(self.at) {
            Some(Token::Word(word)) => word.text == close,
            Some(Token::Operator(operator)) => *operator == close,
            _ => false,
        };
        closed.then(|| self.at += 1)
    }

    fn body(&mut self) -> Option<()> {
        self.expect("do")?;
        self.list(&["done"])?;
        self.expect("done")
    }
}
