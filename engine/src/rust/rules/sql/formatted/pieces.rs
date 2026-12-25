use super::{assigned, quoted};
use crate::rust::bindings::Bindings;
use crate::rust::rules::support::{View, arguments, callee, receiver};

const STEPS: usize = 6;

const SAME_TEXT: &[&str] = &["as_str", "to_string", "to_owned", "into", "clone", "as_ref"];

const WRAPS: &[&str] = &["from", "AssertSqlSafe"];

pub enum Piece<'f> {
    Text(Literal<'f>),
    Value(u32),
}

#[derive(Clone, Copy)]
pub struct Literal<'f> {
    pub text: &'f str,
    pub raw: bool,
}

struct Written<'f> {
    literal: Literal<'f>,
    node: u32,
    start: usize,
}

pub struct Reader<'v, 'f> {
    pub view: &'v View<'f>,
    pub bindings: &'v Bindings,
}

struct Given<'f> {
    placed: Vec<u32>,
    named: Vec<(&'f str, u32)>,
}

impl<'f> Reader<'_, 'f> {
    pub fn read(&self, sql: u32) -> Vec<Piece<'f>> {
        let mut found = Vec::new();
        self.add(sql, STEPS, &mut found);
        found
    }

    fn add(&self, node: u32, steps: usize, found: &mut Vec<Piece<'f>>) {
        let view = self.view;
        if steps == 0 {
            return found.push(Piece::Value(node));
        }
        match view.kind(node) {
            "string_literal" | "raw_string_literal" | "char_literal" => {
                found.push(Piece::Text(self.written(node).literal))
            }
            "reference_expression" | "parenthesized_expression" => match view.children(node).last() {
                Some(inner) => self.add(*inner, steps, found),
                None => found.push(Piece::Value(node)),
            },
            "binary_expression" if view.nodes[node as usize].marks == "+" => {
                for side in view.children(node) {
                    self.add(*side, steps, found);
                }
            }
            "macro_invocation" => match self.formatted(node) {
                Some((written, given)) => self.fill(&written, &given, steps, found),
                None => found.push(Piece::Value(node)),
            },
            "call_expression" if matches!(view.text(node), "String::new()" | "String::default()") => {}
            "call_expression" => match self.wrapped(node) {
                Some(inner) => self.add(inner, steps - 1, found),
                None => found.push(Piece::Value(node)),
            },
            "identifier" => self.held(node, steps, found),
            _ => found.push(Piece::Value(node)),
        }
    }

    fn wrapped(&self, call: u32) -> Option<u32> {
        let name = callee(self.view, call)?;
        match receiver(self.view, call) {
            Some(value) => SAME_TEXT.contains(&name).then_some(value),
            None => arguments(self.view, call)
                .first()
                .copied()
                .filter(|_| WRAPS.contains(&name)),
        }
    }

    fn held(&self, name: u32, steps: usize, found: &mut Vec<Piece<'f>>) {
        let view = self.view;
        let held = self
            .bindings
            .resolve(name)
            .filter(|held| view.kind(held.holder) == "let_declaration");
        let Some(held) = held else {
            return found.push(Piece::Value(name));
        };
        let assigned = assigned::last(view, self.bindings, name);
        let value = match assigned {
            Some(assigned) => view.field(assigned, "right"),
            None => view.field(held.holder, "value"),
        };
        let Some(value) = value else {
            return found.push(Piece::Value(name));
        };
        self.add(value, steps - 1, found);
        let after = view.nodes[assigned.unwrap_or(held.holder) as usize].end;
        let within = view.parent(held.holder).unwrap_or(held.holder);
        let reads = view.below(within).take_while(|read| *read < name);
        for read in reads.filter(|read| view.nodes[*read as usize].start >= after) {
            if assigned::same(view, self.bindings, read, held)
                && let Some(more) = self.appended(read)
            {
                self.add(more, steps - 1, found);
            }
        }
    }

    fn appended(&self, read: u32) -> Option<u32> {
        let view = self.view;
        let mut outer = view.parent(read)?;
        if view.kind(outer) == "compound_assignment_expr" && view.field(outer, "left") == Some(read) {
            return view.field(outer, "right");
        }
        if view.kind(outer) == "field_expression" {
            let call = view
                .parent(outer)
                .filter(|call| view.kind(*call) == "call_expression")?;
            let pushed = receiver(view, call) == Some(read) && matches!(callee(view, call), Some("push_str" | "push"));
            return pushed.then(|| arguments(view, call).first().copied()).flatten();
        }
        let mut target = read;
        if view.kind(outer) == "reference_expression" {
            target = outer;
            outer = view.parent(outer)?;
        }
        let first = view.kind(outer) == "token_tree" && view.children(outer).first() == Some(&target);
        view.parent(outer)
            .filter(|call| first && writes(self.macro_name(*call)))
    }

    fn macro_name(&self, node: u32) -> &'f str {
        let name = self
            .view
            .field(node, "macro")
            .map(|name| self.view.text(name))
            .unwrap_or_default();
        name.rsplit("::").next().unwrap_or_default()
    }

    fn formatted(&self, node: u32) -> Option<(Written<'f>, Given<'f>)> {
        let view = self.view;
        let name = self.macro_name(node);
        if name != "format" && !writes(name) {
            return None;
        }
        let list = view
            .children(node)
            .iter()
            .copied()
            .find(|child| view.kind(*child) == "token_tree")?;
        let mut given = Given {
            placed: Vec::new(),
            named: Vec::new(),
        };
        for argument in view.children(list) {
            if view.kind(*argument) == "macro_field" {
                let name = view.field(*argument, "name").map(|name| view.text(name))?;
                given.named.push((name, view.field(*argument, "value")?));
            } else {
                given.placed.push(*argument);
            }
        }
        if writes(name) && !given.placed.is_empty() {
            given.placed.remove(0);
        }
        let text = (!given.placed.is_empty()).then(|| given.placed.remove(0))?;
        matches!(view.kind(text), "string_literal" | "raw_string_literal").then(|| (self.written(text), given))
    }

    fn written(&self, node: u32) -> Written<'f> {
        let whole = self.view.text(node);
        let mark = if self.view.kind(node) == "char_literal" {
            '\''
        } else {
            '"'
        };
        let open = whole.find(mark).map_or(0, |quote| quote + 1);
        let close = whole.rfind(mark).unwrap_or(whole.len()).max(open);
        let raw = whole.starts_with('r');
        let start = self.view.nodes[node as usize].start + open;
        Written {
            literal: Literal {
                text: &whole[open..close],
                raw,
            },
            node,
            start,
        }
    }

    fn fill(&self, written: &Written<'f>, given: &Given<'f>, steps: usize, found: &mut Vec<Piece<'f>>) {
        let Literal { text, raw } = written.literal;
        let (mut kept, mut next, mut at) = (0, 0, 0);
        while let Some(open) = text[at..].find('{').map(|found| at + found) {
            if text[open + 1..].starts_with('{') {
                at = open + 2;
                continue;
            }
            let Some(close) = text[open..].find('}').map(|found| open + found) else {
                break;
            };
            let name = text[open + 1..close].split(':').next().unwrap_or_default().trim();
            let value = if name.is_empty() {
                next += 1;
                given.placed.get(next - 1).copied()
            } else if let Ok(place) = name.parse::<usize>() {
                given.placed.get(place).copied()
            } else {
                let named = given
                    .named
                    .iter()
                    .find(|(given, _)| *given == name)
                    .map(|(_, value)| *value);
                named.or_else(|| self.captured(written.node, written.start + open + 1))
            };
            found.push(Piece::Text(Literal {
                text: &text[kept..open],
                raw,
            }));
            if let Some(value) = value {
                self.place(value, steps, found);
            }
            kept = close + 1;
            at = kept;
        }
        found.push(Piece::Text(Literal {
            text: &text[kept..],
            raw,
        }));
    }

    fn place(&self, value: u32, steps: usize, found: &mut Vec<Piece<'f>>) {
        let mut inner = Vec::new();
        self.add(value, steps - 1, &mut inner);
        if quoted::opens(&inner)
            || inner
                .iter()
                .any(|piece| matches!(piece, Piece::Text(text) if text.text.contains('\'')))
        {
            found.extend(inner);
        } else {
            found.push(Piece::Value(value));
        }
    }

    fn captured(&self, literal: u32, start: usize) -> Option<u32> {
        let view = self.view;
        view.below(literal).find(|inner| {
            let node = &view.nodes[*inner as usize];
            node.field == Some("capture") && node.start == start
        })
    }
}

fn writes(name: &str) -> bool {
    matches!(name, "write" | "writeln")
}
