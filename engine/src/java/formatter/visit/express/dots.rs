use super::names::{self, array_base};
use crate::java::formatter::doc::{AsLast, Break, FORCED, Fill, Indent, Manner, Op, Opening, Tag, ZERO};
use crate::java::formatter::input::newlines;
use crate::java::formatter::syntax::{Node, NodeKind};
use crate::java::formatter::visit::Visitor;

/// The last column at which palantir-java-format lets a call start on the line of its chain.
const CHAIN_LIMIT: usize = 80;

fn method_name<'t>(node: &Node<'t>) -> Option<&'t str> {
    match &node.kind {
        NodeKind::Call { name, .. } => Some(name),
        _ => None,
    }
}

impl<'t> Visitor<'_, 't> {
    /// `logger.atInfo().log(...)`, which breaks behind the `(` first.
    pub fn log_statement(&mut self, node: &Node<'t>) -> bool {
        if method_name(node) != Some("log") {
            return false;
        }
        let mut items = vec![node];
        let mut current = Some(node);
        while let Some(Node {
            kind: NodeKind::Call { on, name, .. },
            ..
        }) = current
        {
            if !names::is_log_method(name) {
                return false;
            }
            current = on.as_deref();
            items.extend(current);
        }
        if !matches!(
            current,
            Some(Node {
                kind: NodeKind::Identifier(_),
                ..
            })
        ) {
            return false;
        }
        items.reverse();
        let last = items.len() - 1;
        self.prefixed(&items, false, &[last], Fill::Independent);
        true
    }

    /// A chain of names, calls and array elements with dots between them.
    pub fn chain(&mut self, first: &Node<'t>) {
        let mut items = Vec::new();
        let mut current = first;
        let head = loop {
            items.push(current);
            current = match &array_base(current).kind {
                NodeKind::Select(on, _) | NodeKind::Call { on: Some(on), .. } => on,
                NodeKind::Call { on: None, .. } | NodeKind::Identifier(_) => break None,
                _ => break items.pop(),
            };
        };
        items.reverse();
        let mut needs_dot = false;
        if let Some(head) = head {
            if matches!(head.kind, NodeKind::New { body: Some(_), .. }) {
                self.builder.open(ZERO);
                self.scan(head);
                self.token(".");
            } else {
                let is_block =
                    matches!(head.kind, NodeKind::Literal) && self.input.text[..head.end].ends_with("\"\"\"");
                self.open_head(is_block);
                self.scan(array_base(head));
                if !(is_block && self.is_palantir) {
                    self.builder.unified("");
                }
                needs_dot = true;
            }
            self.indices(head);
            if items.is_empty() {
                self.builder.close();
                return;
            }
        }
        let is_call = |item: &&Node| matches!(item.kind, NodeKind::Call { .. });
        let mut prefixes: Vec<usize> = names::type_prefix(&names::simple_names(&items), self.is_palantir)
            .into_iter()
            .collect();
        let first_call = items.iter().position(|item| is_call(item));
        let skipped = usize::from(head.is_none());
        let calls = items.iter().skip(skipped).filter(|item| is_call(item)).count();
        if let Some(first_call) = first_call.filter(|at| *at > 0 && calls == 1) {
            prefixes.retain(|prefix| *prefix != first_call);
            prefixes.push(first_call);
        }
        if prefixes.is_empty() && matches!(items[0].kind, NodeKind::Identifier("this" | "super")) {
            prefixes.push(1);
        }
        let is_stream = |item: &Node| matches!(method_name(item), Some("stream" | "parallelStream" | "toBuilder"));
        let streams: Vec<usize> = (0..items.len()).filter(|at| is_stream(items[*at])).collect();
        let fill = if streams.is_empty() {
            Fill::Independent
        } else {
            Fill::Unified
        };
        for stream in streams {
            if !prefixes.contains(&stream) {
                prefixes.push(stream);
            }
        }
        if prefixes.is_empty() {
            self.regular(&items, needs_dot);
        } else {
            self.prefixed(&items, needs_dot, &prefixes, fill);
        }
        if head.is_some() {
            self.builder.close();
        }
    }

    fn open_head(&mut self, is_block: bool) {
        let (manner, as_last) = match is_block {
            true => (Manner::InlinePrefix { keeps_indent: false }, AsLast::Always),
            false => (Manner::BreakLast { keeps_indent: true }, AsLast::Simple),
        };
        self.builder.open(Opening {
            limit: Some(CHAIN_LIMIT),
            is_complex: true,
            ..Opening::new(self.plus(4), manner, as_last)
        });
    }

    fn open_chain(&mut self, as_last: AsLast, is_complex: bool, keeps_first: bool) {
        self.builder.open(Opening {
            limit: Some(CHAIN_LIMIT),
            is_complex,
            keeps_first,
            ..Opening::new(self.plus(4), Manner::BreakLast { keeps_indent: false }, as_last)
        });
    }

    fn break_before(&mut self, item: &Node<'t>, fill: Fill, tag: Option<Tag>) {
        self.builder.add(Op::Break(Break {
            fill,
            tag,
            is_limited: method_name(array_base(item)).is_some(),
            ..FORCED
        }));
    }

    /// A chain that breaks before each dot.
    fn regular(&mut self, items: &[&Node<'t>], has_head: bool) {
        let has_more = items.len() > 1;
        let mut needs_dot = has_head;
        if !has_head {
            self.open_chain(AsLast::Simple, has_more, false);
        }
        let least = usize::try_from(self.unit * 4).unwrap_or(4);
        let mut length = if has_head { least } else { 0 };
        for item in items {
            if needs_dot {
                if length > least {
                    self.break_before(item, Fill::Unified, None);
                }
                self.token(".");
                length += 1;
            }
            let indent = if has_more { ZERO } else { self.plus(-4) };
            if !self.filled_first_argument(item, items.len(), indent) {
                let tag = self.builder.tag();
                self.up_to_arguments(item, tag);
                let indent = if has_more || needs_dot { self.plus(4) } else { ZERO };
                self.call_arguments(item, tag, indent);
            }
            if length <= least {
                length += newlines::width(&self.input.text[item.start..item.end]);
            }
            needs_dot = true;
        }
        if !has_head {
            self.builder.close();
        }
    }

    /// `when(...)` and the like at the start of a chain.
    fn filled_first_argument(&mut self, item: &Node<'t>, items: usize, indent: Indent) -> bool {
        let NodeKind::Call {
            on: None,
            types,
            name,
            arguments,
        } = &item.kind
        else {
            return false;
        };
        if items < 2 || newlines::width(name) > 4 || !types.is_empty() || arguments.len() != 1 {
            return false;
        }
        self.builder.open(ZERO);
        self.builder.open(indent);
        self.token(name);
        self.token("(");
        self.scan(&arguments[0]);
        self.builder.close();
        self.token(")");
        self.builder.close();
        true
    }

    /// A chain whose first items, up to each of the prefixes, stay together.
    fn prefixed(&mut self, items: &[&Node<'t>], needs_dot: bool, prefixes: &[usize], fill: Fill) {
        let has_more = prefixes.last().is_some_and(|last| *last + 1 < items.len());
        let has_calls = items.iter().any(|item| method_name(item).is_some());
        let as_last = if has_calls { AsLast::Simple } else { AsLast::Inner };
        self.open_chain(as_last, has_more, true);
        for _ in prefixes {
            self.builder.open(ZERO);
        }
        let mut open = prefixes.to_vec();
        open.sort_unstable();
        let mut open = open.into_iter().peekable();
        let name_tag = self.builder.tag();
        let four = 4 * self.unit;
        for (at, item) in items.iter().enumerate() {
            if at > 0 || needs_dot {
                let is_inside = open.peek().is_some_and(|prefix| at <= *prefix);
                let fill = if is_inside { fill } else { Fill::Unified };
                self.break_before(item, fill, Some(name_tag));
                self.token(".");
            }
            let tag = self.builder.tag();
            self.up_to_arguments(item, tag);
            if open.next_if_eq(&at).is_some() {
                self.builder.close();
            }
            let indent = Indent::If(name_tag, four, if has_more { four } else { 0 });
            self.call_arguments(item, tag, indent);
        }
        for _ in open {
            self.builder.close();
        }
        self.builder.close();
    }

    fn up_to_arguments(&mut self, item: &Node<'t>, tag: Tag) {
        let base = array_base(item);
        match &base.kind {
            NodeKind::Select(_, name) | NodeKind::Identifier(name) => self.token(name),
            NodeKind::Call { types, name, .. } => {
                if !types.is_empty() {
                    self.builder.open(self.plus(4));
                    self.type_arguments(types, ZERO);
                    self.builder.tagged_break(Fill::Unified, "", tag);
                    self.builder.close();
                }
                self.token(name);
            }
            _ => self.scan(base),
        }
    }

    fn call_arguments(&mut self, item: &Node<'t>, tag: Tag, indent: Indent) {
        if let NodeKind::Call { arguments, .. } = &array_base(item).kind {
            let manner = Manner::BreakLast { keeps_indent: true };
            self.builder
                .open(Opening::new(self.plus_if(tag), manner, AsLast::Inner));
            self.arguments(arguments, indent);
            self.builder.close();
        }
        self.indices(item);
    }

    fn indices(&mut self, node: &Node<'t>) {
        let mut indices = Vec::new();
        let mut current = node;
        while let NodeKind::Index(array, index) = &current.kind {
            indices.push(index);
            current = array;
        }
        if indices.is_empty() {
            return;
        }
        self.builder.open(ZERO);
        for index in indices.into_iter().rev() {
            self.token("[");
            self.builder.fill("");
            self.scan(index);
            self.token("]");
        }
        self.builder.close();
    }
}
