//! The table filled straight from oxc's tree. oxc's ESTree serializer decides the shape (which nodes, fields and
//! values typescript-estree has); this serializer keeps the nodes, fields and lists it is handed as table rows, and
//! only strings and numbers pass through text.
use super::Value;
use super::table::{Field, NodeData, Table, interned};
use oxc_ast::ast::Program;
use oxc_data_structures::code_buffer::CodeBuffer;
use oxc_estree::{
    CompactFormatter, ConfigNoFixes, ESTree, ESTreeSpan, SequenceSerializer, Serializer, StructSerializer,
};

struct Builder {
    table: Table,
    /// Strings and numbers as oxc writes them; becomes the table's text.
    text: CodeBuffer,
    formatter: CompactFormatter,
    /// The fields of the nodes still open, innermost last.
    fields: Vec<Field>,
    /// The items of the lists still open, innermost last.
    items: Vec<Value>,
    /// The node or list the last value closed as.
    closed: Option<Value>,
}

impl Builder {
    fn value<T: ESTree + ?Sized>(&mut self, value: &T) -> Value {
        let mark = self.text.len();
        self.closed = None;
        value.serialize(&mut *self);
        self.closed.take().unwrap_or_else(|| self.leaf(mark))
    }

    /// A string, number, boolean or null oxc wrote after `mark`.
    fn leaf(&self, mark: usize) -> Value {
        let written = &self.text.as_bytes()[mark..];
        match written.first() {
            Some(b'"') => Value::Text(mark as u32 + 1, self.text.len() as u32 - 1, written.contains(&b'\\')),
            Some(b't') => Value::Bool(true),
            Some(b'f') => Value::Bool(false),
            Some(b'n') | None => Value::Null,
            Some(_) => Value::Number(
                std::str::from_utf8(written)
                    .ok()
                    .and_then(|text| text.parse().ok())
                    .unwrap_or(f64::NAN),
            ),
        }
    }
}

impl<'b> Serializer for &'b mut Builder {
    type Formatter = CompactFormatter;
    type StructSerializer = Object<'b>;
    type SequenceSerializer = List<'b>;

    fn include_ts_fields(&self) -> bool {
        true
    }

    fn ranges(&self) -> bool {
        false
    }

    fn serialize_struct(self) -> Object<'b> {
        let index = self.table.nodes.len() as u32;
        self.table.nodes.push(NodeData::open());
        let first = self.fields.len();
        Object {
            builder: self,
            index,
            first,
        }
    }

    fn serialize_sequence(self) -> List<'b> {
        let first = self.items.len();
        List { builder: self, first }
    }

    fn record_fix_path(&mut self) {}

    fn buffer_mut(&mut self) -> &mut CodeBuffer {
        &mut self.text
    }

    fn buffer_and_formatter_mut(&mut self) -> (&mut CodeBuffer, &mut CompactFormatter) {
        (&mut self.text, &mut self.formatter)
    }
}

pub(super) struct Object<'b> {
    builder: &'b mut Builder,
    index: u32,
    first: usize,
}

impl StructSerializer for Object<'_> {
    type Config = ConfigNoFixes;
    type Formatter = CompactFormatter;

    fn serialize_field<T: ESTree + ?Sized>(&mut self, key: &'static str, value: &T) {
        let value = self.builder.value(value);
        let Builder { table, text, .. } = &mut *self.builder;
        let node = &mut table.nodes[self.index as usize];
        match (key, value) {
            ("type", Value::Text(start, end, _)) => {
                let name = &text.as_bytes()[start as usize..end as usize];
                node.kind = std::str::from_utf8(name).map_or("", interned);
            }
            ("start", Value::Number(offset)) => node.start = offset as u32,
            ("end", Value::Number(offset)) => node.end = offset as u32,
            ("range", _) => {}
            _ => self.builder.fields.push(Field { key, value }),
        }
    }

    fn serialize_js_field<T: ESTree + ?Sized>(&mut self, _key: &'static str, _value: &T) {}

    fn serialize_ts_field<T: ESTree + ?Sized>(&mut self, key: &'static str, value: &T) {
        self.serialize_field(key, value);
    }

    fn serialize_span<S: ESTreeSpan>(&mut self, span: S) {
        let [start, end] = span.range();
        let node = &mut self.builder.table.nodes[self.index as usize];
        node.start = start;
        node.end = end;
    }

    fn end(self) {
        let Builder {
            table, fields, closed, ..
        } = self.builder;
        table.nodes[self.index as usize].last = table.nodes.len() as u32;
        let parenthesized = table.nodes[self.index as usize].kind == "ParenthesizedExpression";
        *closed = Some(table.close(self.index, &fields[self.first..], parenthesized));
        fields.truncate(self.first);
    }

    fn include_ts_fields(&self) -> bool {
        true
    }

    fn ranges(&self) -> bool {
        false
    }
}

pub(super) struct List<'b> {
    builder: &'b mut Builder,
    first: usize,
}

impl SequenceSerializer for List<'_> {
    fn serialize_element<T: ESTree + ?Sized>(&mut self, value: &T) {
        let value = self.builder.value(value);
        self.builder.items.push(value);
    }

    fn end(self) {
        let Builder {
            table, items, closed, ..
        } = self.builder;
        let start = table.items.len() as u32;
        table.items.extend(items.drain(self.first..));
        *closed = Some(Value::List(start, table.items.len() as u32));
    }
}

pub(super) fn build(program: &Program) -> Table {
    let mut builder = Builder {
        table: Table::default(),
        text: CodeBuffer::with_capacity(program.source_text.len()),
        formatter: CompactFormatter,
        fields: Vec::new(),
        items: Vec::new(),
        closed: None,
    };
    program.serialize(&mut builder);
    builder.table.text = builder.text.into_string();
    builder.table
}
