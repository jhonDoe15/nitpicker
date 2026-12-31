use crate::java::formatter::doc::{AsLast, Fill, Manner, Opening, ZERO};
use crate::java::formatter::syntax::{Node, NodeKind};
use crate::java::formatter::visit::Visitor;
use std::collections::VecDeque;

/// The annotations of the array dimensions that have some.
pub type Dimensions<'n, 't> = VecDeque<&'n [Node<'t>]>;

/// The type within all dimensions, and their annotations; sorted as they stand in the text.
pub fn extracted<'n, 't>(node: &'n Node<'t>, is_sorted: bool) -> (&'n Node<'t>, Dimensions<'n, 't>) {
    let mut dimensions = Dimensions::new();
    let mut base = node;
    loop {
        base = match &base.kind {
            NodeKind::Array(element) => element,
            NodeKind::Annotated(annotations, array) if matches!(array.kind, NodeKind::Array(_)) => {
                dimensions.push_back(annotations);
                array
            }
            _ => break,
        };
    }
    if is_sorted {
        dimensions
            .make_contiguous()
            .sort_by_key(|annotations| annotations[0].start);
    }
    (base, dimensions)
}

/// The most columns of an item that may share its line with others.
const SHORT: usize = 10;

impl<'t> Visitor<'_, 't> {
    /// Prints the dimensions that follow in the text; what they hold comes from the lists.
    pub fn dimensions(&mut self, sizes: &[Node<'t>], annotations: &mut Dimensions<'_, 't>) {
        let mut sizes = sizes.iter();
        let mut is_annotated = false;
        loop {
            let flat = if is_annotated { " " } else { "" };
            match self.builder.peek() {
                "@" => {
                    let Some(own) = annotations.pop_front() else {
                        return;
                    };
                    self.builder.fill(" ");
                    self.annotations(own, false);
                    is_annotated = true;
                    continue;
                }
                "[" => {
                    self.builder.fill(flat);
                    self.token("[");
                    if self.builder.peek() != "]" {
                        match sizes.next() {
                            Some(size) => self.scan(size),
                            None => self.builder.has_failed = true,
                        }
                    }
                    self.token("]");
                }
                "." if self.builder.peek_at(1) == "." => {
                    self.builder.fill(flat);
                    self.signs("...");
                }
                _ => return,
            }
            is_annotated = false;
        }
    }

    pub fn array_type(&mut self, node: &Node<'t>) {
        let (base, mut dimensions) = extracted(node, true);
        self.builder
            .open(Opening::new(self.plus(4), Manner::Break, AsLast::Inner));
        self.scan(base);
        self.dimensions(&[], &mut dimensions);
        self.builder.close();
    }

    pub fn new_array(&mut self, node: &Node<'t>, is_in_annotation: bool) {
        let NodeKind::NewArray {
            of_type,
            annotations,
            sizes,
            values,
        } = &node.kind
        else {
            return;
        };
        if let Some(of_type) = of_type {
            self.builder.open(self.plus(4));
            self.token("new");
            self.builder.space();
            self.scan(of_type);
            self.builder.open(ZERO);
            let mut dimensions = annotations.iter().map(Vec::as_slice).collect();
            self.dimensions(sizes, &mut dimensions);
            self.builder.close();
            self.builder.close();
        }
        if let Some(values) = values {
            if of_type.is_some() {
                self.builder.space();
            }
            self.array_values(values, is_in_annotation);
        }
    }

    fn array_values(&mut self, values: &[Node<'t>], is_in_annotation: bool) {
        let Some(last) = values.last() else {
            self.opening_brace();
            self.builder.guess(",");
            self.closing_brace();
            return;
        };
        if let Some(columns) = self.tabular(values) {
            self.table(values, columns);
            return;
        }
        let is_short = self.has_only_short(values);
        let is_filled = is_short || !is_in_annotation;
        self.open_values();
        self.opening_brace();
        let next = self.input.token_at(last.end);
        let has_comma = next.is_some_and(|token| self.input.of(token.tok) == ",");
        self.builder
            .break_op(if has_comma { Fill::Forced } else { Fill::Unified }, "", ZERO);
        if is_filled {
            self.builder.open(ZERO);
        }
        self.list(values, ",", if is_short { Fill::Independent } else { Fill::Unified });
        self.builder.guess(",");
        if is_filled {
            self.builder.close();
        }
        self.end_of_values();
    }

    fn table(&mut self, values: &[Node<'t>], columns: usize) {
        self.open_values();
        self.token("{");
        self.builder.forced();
        for (at, row) in values.chunks(columns).enumerate() {
            if at > 0 {
                self.builder.forced();
            }
            let is_flush = columns == 1 || matches!(row[0].kind, NodeKind::NewArray { .. });
            self.builder.open(if is_flush { ZERO } else { self.plus(4) });
            self.list(row, ",", Fill::Independent);
            self.builder.guess(",");
            self.builder.close();
        }
        self.end_of_values();
    }

    fn open_values(&mut self) {
        if self.is_palantir {
            self.builder.open(Opening::new(ZERO, Manner::Break, AsLast::Always));
        }
        self.builder
            .open(Opening::new(self.plus(2), Manner::Break, AsLast::Always));
    }

    fn end_of_values(&mut self) {
        if self.is_palantir {
            self.builder.close();
            self.builder.unified("");
            self.closing_brace();
            self.builder.close();
            return;
        }
        let indent = self.plus(-2);
        self.builder.break_op(Fill::Unified, "", indent);
        self.builder.close();
        self.closing_brace();
    }

    /// Whether each item, its comments included, has fewer than ten columns.
    pub fn has_only_short<'n>(&self, items: impl IntoIterator<Item = &'n Node<'t>>) -> bool
    where
        't: 'n,
    {
        items.into_iter().all(|item| {
            let ends = self.input.token_at(item.start).zip(self.input.token_at(item.end - 1));
            let Some((first, last)) = ends else {
                return false;
            };
            let toks = &self.input.toks;
            let comments = |list: &[usize]| {
                list.iter()
                    .copied()
                    .filter(|tok| toks[*tok].is_comment())
                    .collect::<Vec<_>>()
            };
            let start = comments(&first.before)
                .first()
                .map_or(toks[first.tok].start, |tok| toks[*tok].start);
            let end = comments(&last.after)
                .last()
                .map_or(toks[last.tok].end, |tok| toks[*tok].end);
            crate::java::formatter::input::newlines::width(&self.input.text[start..end]) < SHORT
        })
    }
}
