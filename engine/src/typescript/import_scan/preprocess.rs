//! `ts.preProcessFile(text, true, true)`: the module names of `importedFiles`, in the compiler's order.
use super::identifiers::{AS, DECLARE, EXPORT, FROM, IMPORT, MODULE, REQUIRE, TYPE, is_keyword};
use super::scanner::{
    ASTERISK, CLOSE_BRACE, CLOSE_BRACKET, COMMA, DOT, END_OF_FILE, EQUALS, IDENTIFIER, Kind, NO_SUBSTITUTION_TEMPLATE,
    OPEN_BRACE, OPEN_BRACKET, OPEN_PAREN, STRING_LITERAL, Scanner, TEMPLATE_HEAD, TEMPLATE_TAIL,
};

const DEFINE: [u16; 6] = [100, 101, 102, 105, 110, 101];

struct PreProcess<'t> {
    scanner: Scanner<'t>,
    last: Kind,
    current: Kind,
    braces: i64,
    external: bool,
    imported: Vec<Vec<u16>>,
    ambient: Vec<(Vec<u16>, i64)>,
}

fn is_name(token: Kind) -> bool {
    token == IDENTIFIER || is_keyword(token)
}

impl PreProcess<'_> {
    fn next(&mut self) -> Kind {
        self.last = self.current;
        self.current = self.scanner.scan();
        match self.current {
            OPEN_BRACE => self.braces += 1,
            CLOSE_BRACE => self.braces -= 1,
            _ => {}
        }
        self.current
    }

    fn token(&self) -> Kind {
        self.scanner.state.token
    }

    fn record(&mut self) {
        self.imported.push(self.scanner.state.value.clone());
        if self.braces == 0 {
            self.external = true;
        }
    }

    fn declare(&mut self) -> bool {
        if self.token() != DECLARE {
            return false;
        }
        if self.next() == MODULE && self.next() == STRING_LITERAL {
            self.ambient.push((self.scanner.state.value.clone(), self.braces));
        }
        true
    }

    /// `{ ... } from "x"` after `import` or `export`.
    fn braced_from(&mut self) {
        let mut token = self.next();
        while token != CLOSE_BRACE && token != END_OF_FILE {
            token = self.next();
        }
        if token == CLOSE_BRACE && self.next() == FROM && self.next() == STRING_LITERAL {
            self.record();
        }
    }

    fn import(&mut self) -> bool {
        if self.last == DOT || self.token() != IMPORT {
            return false;
        }
        let mut token = self.next();
        if token == OPEN_PAREN {
            token = self.next();
            if token == STRING_LITERAL || token == NO_SUBSTITUTION_TEMPLATE {
                self.record();
            }
            return true;
        }
        if token == STRING_LITERAL {
            self.record();
            return true;
        }
        if token == TYPE {
            let after = self.scanner.peek();
            if after != FROM && (after == ASTERISK || after == OPEN_BRACE || is_name(after)) {
                token = self.next();
            }
        }
        if is_name(token) {
            token = self.next();
            match token {
                FROM => {
                    token = self.next();
                    if token == STRING_LITERAL {
                        self.record();
                        return true;
                    }
                }
                EQUALS => {
                    if self.require_call(true, false) {
                        return true;
                    }
                }
                COMMA => token = self.next(),
                _ => return true,
            }
        }
        if token == OPEN_BRACE {
            self.braced_from();
        } else if token == ASTERISK
            && self.next() == AS
            && is_name(self.next())
            && self.next() == FROM
            && self.next() == STRING_LITERAL
        {
            self.record();
        }
        true
    }

    fn export(&mut self) -> bool {
        if self.token() != EXPORT {
            return false;
        }
        if self.braces == 0 {
            self.external = true;
        }
        let mut token = self.next();
        if token == TYPE {
            let after = self.scanner.peek();
            if after == ASTERISK || after == OPEN_BRACE {
                token = self.next();
            }
        }
        if token == OPEN_BRACE {
            self.braced_from();
        } else if token == ASTERISK {
            if self.next() == FROM && self.next() == STRING_LITERAL {
                self.record();
            }
        } else if token == IMPORT {
            token = self.next();
            if token == TYPE && is_name(self.scanner.peek()) {
                token = self.next();
            }
            if is_name(token) && self.next() == EQUALS && self.require_call(true, false) {
                return true;
            }
        }
        true
    }

    fn require_call(&mut self, skip_current: bool, templates: bool) -> bool {
        let token = if skip_current { self.next() } else { self.token() };
        if token != REQUIRE {
            return false;
        }
        if self.next() == OPEN_PAREN {
            let token = self.next();
            if token == STRING_LITERAL || (templates && token == NO_SUBSTITUTION_TEMPLATE) {
                self.record();
            }
        }
        true
    }

    fn define(&mut self) -> bool {
        if self.token() != IDENTIFIER || self.scanner.state.value != DEFINE {
            return false;
        }
        if self.next() != OPEN_PAREN {
            return true;
        }
        let mut token = self.next();
        if token == STRING_LITERAL || token == NO_SUBSTITUTION_TEMPLATE {
            token = self.next();
            if token != COMMA {
                return true;
            }
            token = self.next();
        }
        if token != OPEN_BRACKET {
            return true;
        }
        token = self.next();
        while token != CLOSE_BRACKET && token != END_OF_FILE {
            if token == STRING_LITERAL || token == NO_SUBSTITUTION_TEMPLATE {
                self.record();
            }
            token = self.next();
        }
        true
    }

    /// The tokens inside a template with substitutions, read with the scanner alone as the compiler does.
    fn template(&mut self) {
        let mut stack = vec![TEMPLATE_HEAD];
        while !stack.is_empty() {
            match self.scanner.scan() {
                END_OF_FILE => break,
                IMPORT => {
                    self.import();
                }
                TEMPLATE_HEAD => stack.push(TEMPLATE_HEAD),
                OPEN_BRACE => stack.push(OPEN_BRACE),
                CLOSE_BRACE if stack.last() == Some(&TEMPLATE_HEAD) => {
                    if self.scanner.rescan_template() == TEMPLATE_TAIL {
                        stack.pop();
                    }
                }
                CLOSE_BRACE => {
                    stack.pop();
                }
                _ => {}
            }
        }
        self.next();
    }

    fn run(&mut self) {
        self.next();
        loop {
            if self.token() == END_OF_FILE {
                break;
            }
            if self.token() == TEMPLATE_HEAD {
                self.template();
            }
            let consumed =
                self.declare() || self.import() || self.export() || self.require_call(false, true) || self.define();
            if !consumed {
                self.next();
            }
        }
    }
}

pub fn imported_files(text: &[u16]) -> Vec<Vec<u16>> {
    let mut pass = PreProcess {
        scanner: Scanner::new(text),
        last: 0,
        current: 0,
        braces: 0,
        external: false,
        imported: Vec::new(),
        ambient: Vec::new(),
    };
    pass.run();
    let external = pass.external;
    let mut imported = pass.imported;
    imported.extend(
        pass.ambient
            .into_iter()
            .filter(|(_, depth)| external || *depth != 0)
            .map(|(name, _)| name),
    );
    imported
}
