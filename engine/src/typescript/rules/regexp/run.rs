//! One regular expression as the rules see it, `RegExpContext` of the plugin: the parsed pattern, its flags, and
//! reports placed where `getRegexpLocation` places them.
use super::analysis::Flags;
use super::analysis::cache::Analysis;
use super::ast::{Id, Pattern};
use super::source::{Place, Source};
use crate::engine::finding::Finding;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::{Context, Reported};

pub struct Run<'r, 'c, 'a, 's, 'v> {
    pub pattern: &'r Pattern,
    pub flags: Flags,
    pub source: &'r Source<'v>,
    pub context: &'c mut Context<'a, 's>,
    /// The literal or `RegExp` call that makes the regular expression: `regexpNode` of the plugin.
    pub regexp: Node<'v>,
    /// Set when a report would quote a lone surrogate: the file is then left to ESLint.
    pub refused: bool,
    pub analysis: Analysis<'r>,
}

/// `mention` of the plugin: a quoted text with its control characters escaped.
pub fn mention(text: &str) -> String {
    format!("'{}'", escape_controls(text))
}

fn escape_control(control: char) -> String {
    match control {
        '\t' => "\t".to_string(),
        '\n' => "\\n".to_string(),
        '\r' => "\\r".to_string(),
        other => format!("\\x{:02x}", u32::from(other)),
    }
}

fn escape_controls(text: &str) -> String {
    let mut out = String::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match (character, characters.peek().copied()) {
            ('\\', Some(next)) => {
                characters.next();
                if u32::from(next) < 32 {
                    out.push_str(&escape_control(next));
                } else {
                    out.push('\\');
                    out.push(next);
                }
            }
            (control, _) if u32::from(control) < 32 => out.push_str(&escape_control(control)),
            (other, _) => out.push(other),
        }
    }
    out
}

impl Run<'_, '_, '_, '_, '_> {
    /// `node.raw`; a lone surrogate in it leaves the file to ESLint.
    pub fn raw(&mut self, id: Id) -> String {
        self.pattern.raw(id).unwrap_or_else(|| {
            self.refused = true;
            String::new()
        })
    }

    pub fn text(&mut self, start: u32, end: u32) -> String {
        self.pattern.text(start, end).unwrap_or_else(|| {
            self.refused = true;
            String::new()
        })
    }

    fn place(&self, (offset, extra): Place) -> (usize, usize) {
        let file = self.context.file;
        let line = file.lines.line(offset) as usize;
        let column = (file.lines.column_utf16(file.text, offset) + extra) as usize + 1;
        let mark = usize::from(line == 1 && file.text.starts_with('\u{feff}') && offset > 0);
        (line, column - mark)
    }

    /// Reports `message` for `rule` at the pattern range `start..end`, in UTF-16 units of the pattern.
    pub fn report(&mut self, rule: &str, (start, end): (u32, u32), message: String) {
        if !self.context.selected.contains(&rule) {
            return;
        }
        let (low, high) = self.source.range(self.context.file.text, start, end);
        let (line, column) = self.place(low);
        let finding = Finding {
            file: self.context.display().to_string(),
            line,
            column,
            rule: rule.to_string(),
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        };
        let end = Some(self.place(high));
        self.context.findings.push(Reported {
            finding,
            end,
            conditions: Vec::new(),
            offered: Default::default(),
            silenced_over: None,
            halves: None,
        });
    }

    /// Reports over two nodes: from whichever starts first to whichever ends last, as places in the file.
    pub fn report_union(&mut self, rule: &str, one: Id, other: Id, message: String) {
        if !self.context.selected.contains(&rule) {
            return;
        }
        let places = |id: Id| {
            let node = self.pattern.node(id);
            let (low, high) = self.source.range(self.context.file.text, node.start, node.end);
            (self.place(low), self.place(high))
        };
        let ((one_start, one_end), (other_start, other_end)) = (places(one), places(other));
        let start = one_start.min(other_start);
        let end = one_end.max(other_end);
        let file = self.context.display().to_string();
        let (line, column, rule) = (start.0, start.1, rule.to_string());
        let finding = Finding {
            file,
            line,
            column,
            rule,
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        };
        let reported = Reported {
            finding,
            end: Some(end),
            conditions: Vec::new(),
            offered: Default::default(),
            silenced_over: None,
            halves: None,
        };
        self.context.findings.push(reported);
    }

    /// Reports at a node's own range.
    pub fn report_node(&mut self, rule: &str, id: Id, message: String) {
        let node = self.pattern.node(id);
        self.report(rule, (node.start, node.end), message);
    }

    /// `mention(node)`: the node's text, quoted.
    pub fn mention(&mut self, id: Id) -> String {
        mention(&self.raw(id))
    }

    /// `mentionChar`: a character or range with its code points.
    pub fn mention_char(&mut self, id: Id) -> String {
        let node = self.pattern.node(id);
        let code = |value: u32| format!("U+{value:04x}");
        let (kind, value, children) = (node.kind, node.value, node.children.clone());
        let quoted = self.mention(id);
        match kind {
            super::ast::Kind::Character => format!("{quoted} ({})", code(value)),
            super::ast::Kind::CharacterClassRange => {
                let (low, high) = (
                    self.pattern.node(children[0]).value,
                    self.pattern.node(children[1]).value,
                );
                format!("{quoted} ({} - {})", code(low), code(high))
            }
            _ => quoted,
        }
    }

    /// Whether `rule` runs, so that a rule skips its work when not selected.
    pub fn wants(&self, rule: &str) -> bool {
        self.context.selected.contains(&rule)
    }
}
