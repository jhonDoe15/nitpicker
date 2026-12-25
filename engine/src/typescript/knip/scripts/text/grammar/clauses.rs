//! `case` blocks and `[[ … ]]` tests: knip walks no command of either, so the parser only finds where they end.
use super::super::shell::Token;
use super::Parser;

const UNARY_TESTS: [&str; 26] = [
    "-a", "-b", "-c", "-d", "-e", "-f", "-g", "-h", "-k", "-p", "-r", "-s", "-t", "-u", "-v", "-w", "-x", "-z", "-n",
    "-o", "-N", "-S", "-L", "-G", "-O", "-R",
];

const BINARY_TESTS: [&str; 12] = [
    "==", "!=", "=", "-eq", "-ne", "-lt", "-le", "-gt", "-ge", "-nt", "-ot", "-ef",
];

impl Parser<'_> {
    /// `case word in (pattern | pattern) list ;; … esac`, items ended by `;;`, `;&` or `;;&` (the last one may end
    /// at `esac`); knip walks none of it, so the commands are read and dropped.
    pub(super) fn case_clause(&mut self) -> Option<()> {
        let walked = self.commands.len();
        self.at += 1;
        self.peek_word()?;
        self.at += 1;
        self.skip_newlines();
        self.expect("in")?;
        loop {
            self.skip_newlines();
            if self.expect("esac").is_some() {
                break;
            }
            if self.peek_operator() == Some("(") {
                self.at += 1;
            }
            loop {
                self.peek_word()?;
                self.at += 1;
                match self.peek_operator()? {
                    "|" => self.at += 1,
                    ")" => break,
                    _ => return None,
                }
            }
            self.at += 1;
            self.list(&["esac"])?;
            if matches!(self.peek_operator(), Some(";;" | ";&" | ";;&")) {
                self.at += 1;
            }
        }
        self.commands.truncate(walked);
        Some(())
    }

    /// `[[ … ]]`: `||` of `&&` of `!`-negated primaries (`-op word`, `word op word`, `word =~ regex`, `word`) and
    /// nothing else; groups and words that unbash could read as part of the expression syntax are refused.
    pub(super) fn test(&mut self) -> Option<()> {
        self.at += 1;
        loop {
            while self.peek_word() == Some("!") {
                self.at += 1;
            }
            let first = self.operand()?;
            if UNARY_TESTS.contains(&first) {
                self.operand()?;
            } else if self.peek_word() == Some("=~") {
                self.at += 1;
                matches!(self.tokens.get(self.at), Some(Token::Regex)).then(|| self.at += 1)?;
            } else if self.peek_word().is_some_and(|word| BINARY_TESTS.contains(&word)) {
                self.at += 1;
                self.operand()?;
            }
            match self.peek_operator() {
                Some("&&" | "||") => self.at += 1,
                _ => return self.expect("]]"),
            }
        }
    }

    fn operand(&mut self) -> Option<&'static str> {
        let word = self
            .peek_word()
            .filter(|word| !matches!(*word, "!" | "[[" | "]]" | "=~"))?;
        let unary = UNARY_TESTS.iter().find(|op| **op == word).copied().unwrap_or("");
        self.at += 1;
        Some(unary)
    }
}
