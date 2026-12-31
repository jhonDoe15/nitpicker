use crate::java::formatter::doc::{Break, FORCED, Fill, Op, Tag, ZERO};
use crate::java::formatter::syntax::{Modifiers, Node, NodeKind};
use crate::java::formatter::visit::Visitor;
use std::collections::VecDeque;

#[derive(Clone, Copy)]
pub enum Item<'n, 't> {
    Word(&'t str),
    Annotation(&'n Node<'t>),
}

/// The modifiers and annotations of a declaration, and the annotations behind them that belong to its type.
#[derive(Default)]
pub struct Split<'n, 't> {
    pub declaration: Vec<Item<'n, 't>>,
    pub on_type: Vec<&'n Node<'t>>,
    /// Whether they belong to a component of a record.
    pub is_component: bool,
}

impl Split<'_, '_> {
    pub fn has_annotation(&self) -> bool {
        self.declaration.iter().any(|item| matches!(item, Item::Annotation(_)))
    }
}

fn is_modifier(word: &str) -> bool {
    const WORDS: [&str; 15] = [
        "public",
        "protected",
        "private",
        "abstract",
        "static",
        "final",
        "transient",
        "volatile",
        "synchronized",
        "native",
        "strictfp",
        "default",
        "sealed",
        "non",
        "-",
    ];
    WORDS.contains(&word)
}

impl<'t> Visitor<'_, 't> {
    pub fn has_arguments(annotations: &[Node<'t>]) -> bool {
        let has_some = |node: &Node| matches!(&node.kind, NodeKind::Annotation(_, arguments) if !arguments.is_empty());
        annotations.iter().any(has_some)
    }

    pub fn split<'n>(&self, annotations: &'n [Node<'t>]) -> Split<'n, 't> {
        if annotations.is_empty() && !is_modifier(self.builder.peek()) {
            return Split::default();
        }
        let input = self.input;
        let is_inside = |tok: usize| {
            let start = input.toks[tok].start;
            annotations.iter().any(|node| node.start <= start && start < node.end)
        };
        let toks = self
            .builder
            .upcoming(|tok| is_inside(tok) || is_modifier(input.of(tok)));
        let words = toks.into_iter().filter(|tok| !is_inside(*tok));
        let mut items: Vec<(usize, Item)> = words
            .map(|tok| (input.toks[tok].start, Item::Word(input.of(tok))))
            .collect();
        items.extend(annotations.iter().map(|node| (node.start, Item::Annotation(node))));
        items.sort_by_key(|(start, _)| *start);
        let mut split = Split {
            declaration: items.into_iter().map(|(_, item)| item).collect(),
            ..Split::default()
        };
        while let Some(Item::Annotation(node)) = split.declaration.last().copied().filter(|item| self.is_on_type(*item))
        {
            split.on_type.insert(0, node);
            split.declaration.pop();
        }
        split
    }

    fn is_on_type(&self, item: Item<'_, 't>) -> bool {
        let Item::Annotation(Node {
            kind: NodeKind::Annotation(name, _),
            ..
        }) = item
        else {
            return false;
        };
        matches!(name.kind, NodeKind::Identifier(name) if self.type_annotations.contains(name))
    }

    /// Prints modifiers and the break behind them; the annotations of the type are left to the caller.
    pub fn split_modifiers<'n>(
        &mut self,
        split: Split<'n, 't>,
        is_vertical: bool,
        tag: Option<Tag>,
    ) -> Vec<&'n Node<'t>> {
        let mut items: VecDeque<Item> = split.declaration.into();
        if items.is_empty() {
            return split.on_type;
        }
        let fill = if is_vertical { Fill::Forced } else { Fill::Unified };
        let flat = if is_vertical { "" } else { " " };
        let between = Break {
            fill,
            flat,
            tag,
            ..FORCED
        };
        let trailing = Break {
            is_limited: split.is_component,
            ..between
        };
        self.builder.open(ZERO);
        let mut has_annotation = false;
        while let Some(Item::Annotation(_)) = items.front() {
            if has_annotation {
                self.builder.add(Op::Break(between));
            }
            self.item(&mut items);
            has_annotation = true;
        }
        self.builder.close();
        if has_annotation {
            self.builder.add(Op::Break(trailing));
        }
        if items.is_empty() {
            return split.on_type;
        }
        self.builder.open(ZERO);
        let mut is_after_first = false;
        while !items.is_empty() {
            if is_after_first {
                self.filled_break();
            }
            self.item(&mut items);
            is_after_first = true;
        }
        self.builder.close();
        self.filled_break();
        split.on_type
    }

    fn filled_break(&mut self) {
        self.builder.open(ZERO);
        self.builder.fill(" ");
        self.builder.close();
    }

    fn item(&mut self, items: &mut VecDeque<Item<'_, 't>>) {
        match items.pop_front() {
            Some(Item::Annotation(node)) => self.scan(node),
            Some(Item::Word("non")) => {
                self.token("non");
                self.token("-");
                self.token("sealed");
                items.drain(..items.len().min(2));
            }
            Some(Item::Word(word)) => self.token(word),
            None => {}
        }
    }

    pub fn modifiers<'n>(
        &mut self,
        modifiers: &'n Modifiers<'t>,
        is_vertical: bool,
        tag: Option<Tag>,
    ) -> Vec<&'n Node<'t>> {
        let split = self.split(&modifiers.annotations);
        self.split_modifiers(split, is_vertical, tag)
    }

    pub fn annotations<'n>(&mut self, annotations: impl IntoIterator<Item = &'n Node<'t>>, breaks_after: bool)
    where
        't: 'n,
    {
        let mut is_after_first = false;
        for annotation in annotations {
            if is_after_first {
                self.builder.fill(" ");
            }
            self.scan(annotation);
            is_after_first = true;
        }
        if is_after_first && breaks_after {
            self.builder.fill(" ");
        }
    }

    pub fn vertical_annotations(&mut self, annotations: Vec<&Node<'t>>) {
        for annotation in annotations {
            self.builder.forced();
            self.scan(annotation);
            self.builder.forced();
        }
    }

    pub fn type_modifiers(&mut self, modifiers: &Modifiers<'t>) {
        let on_type = self.modifiers(modifiers, true, None);
        self.vertical_annotations(on_type);
    }
}
