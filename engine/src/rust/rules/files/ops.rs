use super::value::{Context, bare};
use crate::rust::bindings::Hint;
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{View, callee, holder_value, receiver};

const LARGEST_RECORD: u64 = 512;
const NUMBERS: &[&str] = &[
    "u8", "i8", "u16", "i16", "u24", "i24", "u32", "i32", "u48", "i48", "u64", "i64", "u128", "i128", "f32", "f64",
];
const BYTES_OF_A_NUMBER: &[&str] = &["to_le_bytes", "to_be_bytes", "to_ne_bytes"];
const VIEWS: &[&str] = &[
    "as_bytes",
    "into_bytes",
    "as_ref",
    "as_str",
    "as_slice",
    "trim",
    "trim_end",
    "trim_start",
];

pub enum Op {
    Write(String),
    Read(String),
    Encode(String),
    Decode(String),
}

impl Op {
    pub fn writes(&self) -> bool {
        matches!(self, Op::Write(_) | Op::Encode(_))
    }

    pub fn format(&self) -> bool {
        matches!(self, Op::Encode(_) | Op::Decode(_))
    }
}

fn number(method: &str, prefix: &str) -> bool {
    method.strip_prefix(prefix).is_some_and(|kind| NUMBERS.contains(&kind))
}

fn record(view: &View, array: u32) -> bool {
    let text = view.text(array).trim_end_matches(']');
    match text.rsplit_once(';') {
        Some((_, length)) => {
            let digits: String = length
                .trim()
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '_')
                .collect();
            digits
                .replace('_', "")
                .parse::<u64>()
                .is_ok_and(|length| length <= LARGEST_RECORD)
        }
        None => view.children(array).len() as u64 <= LARGEST_RECORD,
    }
}

fn a_line(context: &Context, name: u32) -> bool {
    let view = context.view;
    let Some(binding) = context.bindings.resolve(name) else {
        return false;
    };
    let Some(value) = holder_value(view, binding.holder) else {
        return false;
    };
    match view.kind(binding.holder) {
        "let_declaration" => small_piece(context, value),
        "for_expression" | "closure_parameters" => view.text(value).contains(".lines()"),
        _ => false,
    }
}

fn small_piece(context: &Context, written: u32) -> bool {
    let view = context.view;
    let at = bare(view, written);
    match view.kind(at) {
        "string_literal" | "raw_string_literal" => true,
        "binary_expression" => {
            view.marks(at) == "+" && view.children(at).iter().any(|side| small_piece(context, *side))
        }
        "array_expression" => record(view, at),
        "macro_invocation" => view
            .field(at, "macro")
            .is_some_and(|name| view.text(name).ends_with("format")),
        "identifier" => a_line(context, at),
        "call_expression" => {
            let method = callee(view, at).unwrap_or_default();
            let Some(on) = receiver(view, at) else { return false };
            BYTES_OF_A_NUMBER.contains(&method)
                || method == "to_string"
                || VIEWS.contains(&method) && small_piece(context, on)
        }
        _ => false,
    }
}

fn small_record(context: &Context, buffer: u32) -> bool {
    let view = context.view;
    let at = bare(view, buffer);
    let Some(binding) = context.bindings.resolve(at) else {
        return false;
    };
    let value = view
        .field(binding.holder, "value")
        .filter(|_| view.kind(binding.holder) == "let_declaration");
    value.is_some_and(|value| view.kind(value) == "array_expression" && record(view, value))
}

fn method(context: &Context, call: u32, on: u32) -> Option<(u32, Op)> {
    let view = context.view;
    let name = callee(view, call)?;
    let given = context.arguments(call);
    let first = given.first().copied();
    let text = name == "write_all" && first.is_some_and(|piece| small_piece(context, piece));
    let op = if text || name == "write_fmt" || number(name, "write_") {
        Op::Write(name.to_string())
    } else if name == "read_exact" && first.is_some_and(|buffer| small_record(context, buffer)) || number(name, "read_")
    {
        Op::Read(name.to_string())
    } else {
        return None;
    };
    Some((on, op))
}

const PRIMITIVES: &[&str] = &[
    "u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "u128", "i128", "usize", "isize", "f32", "f64", "bool",
];

fn a_single_value(context: &Context, value: u32) -> bool {
    let view = context.view;
    let at = bare(view, value);
    match view.kind(at) {
        "integer_literal" | "float_literal" | "boolean_literal" | "unit_expression" => true,
        "array_expression" => view.children(at).is_empty(),
        "macro_invocation" => {
            let text: String = view.text(at).split_whitespace().collect();
            text.ends_with("json!({})") || text.ends_with("json!([])")
        }
        "type_cast_expression" => view.field(at, "type").is_some_and(|kind| PRIMITIVES.contains(&view.text(kind))),
        "identifier" => context.bindings.resolve(at).is_some_and(|binding| {
            matches!(&binding.hint, Hint::Written(written) if PRIMITIVES.contains(&written.trim_start_matches('&')))
        }),
        _ => false,
    }
}

fn library(context: &Context, call: u32) -> Option<(u32, Op)> {
    let path = resolved(context.view, call)?;
    let (library, within) = path.split_once("::")?;
    let last = within.rsplit("::").next().unwrap_or_default();
    let serializer = within.ends_with("Serializer::new")
        || within.ends_with("Serializer::pretty")
        || within.ends_with("Serializer::with_formatter");
    let (at, writes) = match (library, last) {
        ("serde_json", "from_reader") => (0, false),
        ("serde_json", "to_writer" | "to_writer_pretty") => (0, true),
        ("serde_json", _) if serializer => (0, true),
        ("bincode", "deserialize_from") => (0, false),
        ("bincode", "serialize_into") => (0, true),
        ("ciborium", "from_reader") => (0, false),
        ("ciborium", "into_writer") => (1, true),
        ("rmp_serde", "from_read") => (0, false),
        ("rmp_serde", "write" | "write_named") => (0, true),
        _ => return None,
    };
    let given = context.arguments(call);
    let written = given.get(usize::from(at == 0)).copied().filter(|_| writes);
    if written.is_some_and(|value| a_single_value(context, value)) {
        return None;
    }
    let subject = *given.get(at)?;
    let op = if writes { Op::Encode(path) } else { Op::Decode(path) };
    Some((subject, op))
}

pub fn of(context: &Context, node: u32) -> Option<(u32, Op)> {
    let view = context.view;
    match view.kind(node) {
        "macro_invocation" => {
            let name = view.text(view.field(node, "macro")?).rsplit("::").next()?;
            if !matches!(name, "write" | "writeln") {
                return None;
            }
            let into = *view.children(*view.children(node).last()?).first()?;
            Some((into, Op::Write(format!("{name}!"))))
        }
        "call_expression" => match receiver(view, node) {
            Some(on) => method(context, node, on),
            None => library(context, node),
        },
        _ => None,
    }
}
