//! Compile-time constant values of expressions, as far as literals, operators and constant fields of the same file give them.
use super::Context;
use super::java_text::{double_to_string, float_to_string};
use crate::engine::source::{SourceFile, children, walk};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::expr::{Binding, Receiver, literal_text, unwrap};
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use std::collections::HashMap;
use tree_sitter::Node;

#[derive(Clone, Debug, PartialEq)]
pub enum Const {
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Bool(bool),
    Char(u16),
    Str(String),
}

#[derive(Clone, Debug)]
struct Eval {
    value: Const,
    small: bool,
}

impl Eval {
    fn plain(value: Const) -> Self {
        Self { value, small: false }
    }
    fn typed(kind: &str, value: Const) -> Option<Self> {
        if kind == "boolean" {
            return matches!(value, Const::Bool(_)).then_some(Self::plain(value));
        }
        let cast = value.cast(kind)?;
        Some(Self {
            value: cast,
            small: matches!(kind, "byte" | "short"),
        })
    }
}

impl Const {
    fn rank(&self) -> Option<u8> {
        Some(match self {
            Const::Int(_) | Const::Char(_) => 0,
            Const::Long(_) => 1,
            Const::Float(_) => 2,
            Const::Double(_) => 3,
            _ => return None,
        })
    }
    fn as_i32(&self) -> Option<i32> {
        Some(match self {
            Const::Int(value) => *value,
            Const::Long(value) => *value as i32,
            Const::Char(value) => i32::from(*value),
            Const::Float(value) => *value as i32,
            Const::Double(value) => *value as i32,
            _ => return None,
        })
    }
    fn as_i64(&self) -> Option<i64> {
        Some(match self {
            Const::Int(value) => i64::from(*value),
            Const::Long(value) => *value,
            Const::Char(value) => i64::from(*value),
            Const::Float(value) => *value as i64,
            Const::Double(value) => *value as i64,
            _ => return None,
        })
    }
    fn as_f32(&self) -> Option<f32> {
        Some(match self {
            Const::Float(value) => *value,
            Const::Double(value) => *value as f32,
            other => other.as_i64()? as f32,
        })
    }
    fn as_f64(&self) -> Option<f64> {
        Some(match self {
            Const::Float(value) => f64::from(*value),
            Const::Double(value) => *value,
            other => other.as_i64()? as f64,
        })
    }
    /// The number as the primitive type of the name, for a cast.
    fn cast(&self, to: &str) -> Option<Const> {
        Some(match to {
            "int" => Const::Int(self.as_i32()?),
            "long" => Const::Long(self.as_i64()?),
            "short" => Const::Int(i32::from(self.as_i32()? as i16)),
            "byte" => Const::Int(i32::from(self.as_i32()? as i8)),
            "char" => Const::Char(self.as_i32()? as u16),
            "float" => Const::Float(self.as_f32()?),
            "double" => Const::Double(self.as_f64()?),
            _ => return None,
        })
    }
    /// The text javac gives when the value joins a string.
    fn shown(&self) -> String {
        match self {
            Const::Int(value) => value.to_string(),
            Const::Long(value) => value.to_string(),
            Const::Float(value) => float_to_string(*value),
            Const::Double(value) => double_to_string(*value),
            Const::Bool(value) => value.to_string(),
            Const::Char(value) => char::from_u32(u32::from(*value)).map_or_default(String::from),
            Const::Str(value) => value.clone(),
        }
    }
}

fn integer(text: &str) -> Option<Const> {
    let clean: String = text.chars().filter(|character| *character != '_').collect();
    let long = clean.ends_with(['l', 'L']);
    let body = clean.trim_end_matches(['l', 'L']);
    let (digits, radix) = if let Some(rest) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        (rest, 16)
    } else if let Some(rest) = body.strip_prefix("0b").or_else(|| body.strip_prefix("0B")) {
        (rest, 2)
    } else if body.len() > 1 && body.starts_with('0') {
        (&body[1..], 8)
    } else {
        (body, 10)
    };
    let value = u64::from_str_radix(digits, radix).ok()?;
    if long {
        return Some(Const::Long(value as i64));
    }
    if radix == 10 && value > 2147483648 || value > 0xFFFF_FFFF {
        return None;
    }
    Some(Const::Int(value as u32 as i32))
}

fn hex_floating(body: &str, float: bool) -> Option<Const> {
    let (digits, exponent) = body.split_once(['p', 'P'])?;
    let mut bit_exp: i64 = exponent.parse().ok()?;
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    if !whole.bytes().chain(fraction.bytes()).all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut mantissa: u64 = 0;
    let mut kept = 0usize;
    let mut sticky = false;
    let mut started = false;
    for (in_fraction, byte) in whole
        .bytes()
        .map(|b| (false, b))
        .chain(fraction.bytes().map(|b| (true, b)))
    {
        let nibble = u64::from((byte as char).to_digit(16)?);
        if !started {
            if nibble == 0 {
                if in_fraction {
                    bit_exp = bit_exp.saturating_sub(4);
                }
                continue;
            }
            started = true;
        }
        if kept < 15 {
            mantissa = (mantissa << 4) | nibble;
            kept += 1;
            if in_fraction {
                bit_exp = bit_exp.saturating_sub(4);
            }
        } else {
            if nibble != 0 {
                sticky = true;
            }
            if !in_fraction {
                bit_exp = bit_exp.saturating_add(4);
            }
        }
    }
    if !started {
        return Some(if float { Const::Float(0.0) } else { Const::Double(0.0) });
    }
    if sticky {
        mantissa |= 1;
    }
    let mut value = mantissa as f64;
    while bit_exp > 0 {
        let step = bit_exp.min(1022);
        value *= f64::from_bits(((1023 + step) as u64) << 52);
        bit_exp -= step;
    }
    while bit_exp < 0 {
        let step = (-bit_exp).min(1022);
        value *= f64::from_bits(((1023 - step) as u64) << 52);
        bit_exp += step;
    }
    Some(if float {
        Const::Float(value as f32)
    } else {
        Const::Double(value)
    })
}

fn floating(text: &str) -> Option<Const> {
    let clean: String = text.chars().filter(|character| *character != '_').collect();
    let float = clean.ends_with(['f', 'F']);
    let body = clean.trim_end_matches(['f', 'F', 'd', 'D']);
    if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        return hex_floating(hex, float);
    }
    if float {
        return body.parse().ok().map(Const::Float);
    }
    body.parse().ok().map(Const::Double)
}

fn character(text: &str) -> Option<Const> {
    let inner = text.strip_prefix('\'')?.strip_suffix('\'')?;
    let mut chars = inner.chars();
    let first = chars.next()?;
    if first != '\\' {
        return Some(Const::Char(first as u32 as u16));
    }
    Some(Const::Char(match chars.next()? {
        'n' => 10,
        't' => 9,
        'r' => 13,
        'b' => 8,
        'f' => 12,
        's' => 32,
        '0'..='7' => u16::from_str_radix(&inner[1..], 8).ok()?,
        'u' => u16::from_str_radix(inner.trim_start_matches('\\').trim_start_matches('u'), 16).ok()?,
        other => other as u32 as u16,
    }))
}

fn unary(operator: &str, value: Const) -> Option<Const> {
    Some(match (operator, value) {
        ("!", Const::Bool(flag)) => Const::Bool(!flag),
        ("+", other) if other.rank().is_some() => promoted(other),
        ("-", Const::Int(number)) => Const::Int(number.wrapping_neg()),
        ("-", Const::Char(number)) => Const::Int(-i32::from(number)),
        ("-", Const::Long(number)) => Const::Long(number.wrapping_neg()),
        ("-", Const::Float(number)) => Const::Float(-number),
        ("-", Const::Double(number)) => Const::Double(-number),
        ("~", Const::Int(number)) => Const::Int(!number),
        ("~", Const::Char(number)) => Const::Int(!i32::from(number)),
        ("~", Const::Long(number)) => Const::Long(!number),
        _ => return None,
    })
}

fn promoted(value: Const) -> Const {
    match value {
        Const::Char(number) => Const::Int(i32::from(number)),
        other => other,
    }
}

fn binary(operator: &str, left: Const, right: Const) -> Option<Const> {
    if operator == "+" && (matches!(left, Const::Str(_)) || matches!(right, Const::Str(_))) {
        return crate::java::types::constant::joined(&left.shown(), &right.shown()).map(Const::Str);
    }
    if let (Const::Str(a), Const::Str(b)) = (&left, &right) {
        return Some(Const::Bool(match operator {
            "==" => a == b,
            "!=" => a != b,
            _ => return None,
        }));
    }
    if let (Const::Bool(a), Const::Bool(b)) = (&left, &right) {
        return Some(Const::Bool(match operator {
            "&&" | "&" => *a && *b,
            "||" | "|" => *a || *b,
            "^" | "!=" => a != b,
            "==" => a == b,
            _ => return None,
        }));
    }
    if matches!(operator, "<<" | ">>" | ">>>") {
        let amount = right.as_i64()?;
        return Some(match promoted(left) {
            Const::Int(number) => {
                let by = (amount & 31) as u32;
                Const::Int(match operator {
                    "<<" => number.wrapping_shl(by),
                    ">>" => number.wrapping_shr(by),
                    _ => ((number as u32).wrapping_shr(by)) as i32,
                })
            }
            Const::Long(number) => {
                let by = (amount & 63) as u32;
                Const::Long(match operator {
                    "<<" => number.wrapping_shl(by),
                    ">>" => number.wrapping_shr(by),
                    _ => ((number as u64).wrapping_shr(by)) as i64,
                })
            }
            _ => return None,
        });
    }
    let rank = left.rank()?.max(right.rank()?);
    if rank >= 2 {
        let (a, b) = (left.as_f64()?, right.as_f64()?);
        let fits = |value: f64| {
            if rank == 2 {
                Const::Float(value as f32)
            } else {
                Const::Double(value)
            }
        };
        return Some(match operator {
            "+" => fits(a + b),
            "-" => fits(a - b),
            "*" => fits(a * b),
            "/" => fits(a / b),
            "%" => fits(a % b),
            "<" => Const::Bool(a < b),
            ">" => Const::Bool(a > b),
            "<=" => Const::Bool(a <= b),
            ">=" => Const::Bool(a >= b),
            "==" => Const::Bool(a == b),
            "!=" => Const::Bool(a != b),
            _ => return None,
        });
    }
    let (a, b) = (left.as_i64()?, right.as_i64()?);
    let whole = |value: i64| {
        if rank == 1 {
            Const::Long(value)
        } else {
            Const::Int(value as i32)
        }
    };
    let (x, y) = if rank == 1 {
        (a, b)
    } else {
        (i64::from(a as i32), i64::from(b as i32))
    };
    Some(match operator {
        "+" => whole(x.wrapping_add(y)),
        "-" => whole(x.wrapping_sub(y)),
        "*" => whole(if rank == 1 {
            x.wrapping_mul(y)
        } else {
            i64::from((x as i32).wrapping_mul(y as i32))
        }),
        "/" if y != 0 => whole(if rank == 1 {
            x.wrapping_div(y)
        } else {
            i64::from((x as i32).wrapping_div(y as i32))
        }),
        "%" if y != 0 => whole(if rank == 1 {
            x.wrapping_rem(y)
        } else {
            i64::from((x as i32).wrapping_rem(y as i32))
        }),
        "&" => whole(x & y),
        "|" => whole(x | y),
        "^" => whole(x ^ y),
        "<" => Const::Bool(x < y),
        ">" => Const::Bool(x > y),
        "<=" => Const::Bool(x <= y),
        ">=" => Const::Bool(x >= y),
        "==" => Const::Bool(x == y),
        "!=" => Const::Bool(x != y),
        _ => return None,
    })
}

pub fn in_file<'a>(
    resolver: &Resolver,
    file: &SourceFile,
    declarations: &[Node<'a>],
) -> HashMap<(String, String), Node<'a>> {
    let mut constants = HashMap::new();
    for &node in declarations {
        let owner = crate::engine::source::parent(node).and_then(crate::engine::source::parent);
        let Some(own) = owner.and_then(|owner| resolver.scope.names.get(&owner.id())) else {
            continue;
        };
        let interface =
            owner.is_some_and(|owner| matches!(owner.kind(), "interface_declaration" | "annotation_type_declaration"));
        if !interface && !has_modifier(node, "final") {
            continue;
        }
        let mut declared = HashMap::new();
        for declarator in declarators(node) {
            if let Some(written) = declarator.child_by_field_name("name") {
                declared.insert(file.text_of(written), declarator.child_by_field_name("value"));
            }
        }
        for (name, value) in declared {
            if let Some(value) = value {
                constants.entry((own.clone(), name.to_string())).or_insert(value);
            }
        }
    }
    constants
}

impl<'a> Context<'a> {
    fn constant_initializer(&self, class: &str, name: &str) -> Option<Node<'a>> {
        self.constants.get(&(class.to_string(), name.to_string())).copied()
    }
}

/// The constants of the JDK classes that code commonly uses; the class files give no numeric values here.
fn library_value(class: &str, name: &str) -> Option<Const> {
    Some(match (class, name) {
        ("java.util.regex.Pattern", "UNIX_LINES") => Const::Int(1),
        ("java.util.regex.Pattern", "CASE_INSENSITIVE") => Const::Int(2),
        ("java.util.regex.Pattern", "COMMENTS") => Const::Int(4),
        ("java.util.regex.Pattern", "MULTILINE") => Const::Int(8),
        ("java.util.regex.Pattern", "LITERAL") => Const::Int(16),
        ("java.util.regex.Pattern", "DOTALL") => Const::Int(32),
        ("java.util.regex.Pattern", "UNICODE_CASE") => Const::Int(64),
        ("java.util.regex.Pattern", "CANON_EQ") => Const::Int(128),
        ("java.util.regex.Pattern", "UNICODE_CHARACTER_CLASS") => Const::Int(256),
        ("java.lang.Integer", "MAX_VALUE") => Const::Int(i32::MAX),
        ("java.lang.Integer", "MIN_VALUE") => Const::Int(i32::MIN),
        ("java.lang.Integer", "SIZE") => Const::Int(32),
        ("java.lang.Integer", "BYTES") => Const::Int(4),
        ("java.lang.Long", "MAX_VALUE") => Const::Long(i64::MAX),
        ("java.lang.Long", "MIN_VALUE") => Const::Long(i64::MIN),
        ("java.lang.Long", "SIZE") => Const::Int(64),
        ("java.lang.Long", "BYTES") => Const::Int(8),
        ("java.lang.Short", "MAX_VALUE") => Const::Int(i32::from(i16::MAX)),
        ("java.lang.Short", "MIN_VALUE") => Const::Int(i32::from(i16::MIN)),
        ("java.lang.Short", "SIZE") => Const::Int(16),
        ("java.lang.Short", "BYTES") => Const::Int(2),
        ("java.lang.Byte", "MAX_VALUE") => Const::Int(127),
        ("java.lang.Byte", "MIN_VALUE") => Const::Int(-128),
        ("java.lang.Byte", "SIZE") => Const::Int(8),
        ("java.lang.Byte", "BYTES") => Const::Int(1),
        ("java.lang.Character", "MAX_VALUE") => Const::Char(u16::MAX),
        ("java.lang.Character", "MIN_VALUE") => Const::Char(0),
        ("java.lang.Character", "MIN_RADIX") => Const::Int(2),
        ("java.lang.Character", "MAX_RADIX") => Const::Int(36),
        ("java.lang.Character", "SIZE") => Const::Int(16),
        ("java.lang.Character", "BYTES") => Const::Int(2),
        ("java.lang.Float", "MAX_VALUE") => Const::Float(f32::MAX),
        ("java.lang.Float", "MIN_VALUE") => Const::Float(f32::from_bits(1)),
        ("java.lang.Float", "MIN_NORMAL") => Const::Float(f32::MIN_POSITIVE),
        ("java.lang.Float", "MIN_EXPONENT") => Const::Int(-126),
        ("java.lang.Float", "MAX_EXPONENT") => Const::Int(127),
        ("java.lang.Float", "NaN") => Const::Float(f32::NAN),
        ("java.lang.Float", "POSITIVE_INFINITY") => Const::Float(f32::INFINITY),
        ("java.lang.Float", "NEGATIVE_INFINITY") => Const::Float(f32::NEG_INFINITY),
        ("java.lang.Float", "SIZE") => Const::Int(32),
        ("java.lang.Float", "BYTES") => Const::Int(4),
        ("java.lang.Double", "MAX_VALUE") => Const::Double(f64::MAX),
        ("java.lang.Double", "MIN_VALUE") => Const::Double(f64::from_bits(1)),
        ("java.lang.Double", "MIN_NORMAL") => Const::Double(f64::MIN_POSITIVE),
        ("java.lang.Double", "MIN_EXPONENT") => Const::Int(-1022),
        ("java.lang.Double", "MAX_EXPONENT") => Const::Int(1023),
        ("java.lang.Double", "NaN") => Const::Double(f64::NAN),
        ("java.lang.Double", "POSITIVE_INFINITY") => Const::Double(f64::INFINITY),
        ("java.lang.Double", "NEGATIVE_INFINITY") => Const::Double(f64::NEG_INFINITY),
        ("java.lang.Double", "SIZE") => Const::Int(64),
        ("java.lang.Double", "BYTES") => Const::Int(8),
        ("java.lang.Math", "PI") => Const::Double(std::f64::consts::PI),
        ("java.lang.Math", "E") => Const::Double(std::f64::consts::E),
        _ => return None,
    })
}

/// What each constant's initializer came to, by how deep it was asked: a constant that uses the one before twice
/// would otherwise be worked out twice as often with every step.
#[derive(Default)]
pub struct Initializers(std::cell::RefCell<std::collections::HashMap<(usize, usize), Option<Eval>>>);

fn initializer(context: &Context, value: Node, depth: usize) -> Option<Eval> {
    let key = (value.id(), depth);
    if let Some(known) = context.initializers.0.borrow().get(&key) {
        return known.clone();
    }
    let found = evaluate(context, value, depth);
    context.initializers.0.borrow_mut().insert(key, found.clone());
    found
}

fn field_value(context: &Context, class: &str, name: &str, declared: &Type, depth: usize) -> Option<Eval> {
    if let Some(found) = library_value(class, name) {
        return match declared {
            Type::Primitive(kind) => Eval::typed(kind, found),
            _ => Some(Eval::plain(found)),
        };
    }
    let value = context.constant_initializer(class, name)?;
    let result = initializer(context, value, depth + 1)?;
    match declared {
        Type::Primitive(kind) => Eval::typed(kind, result.value),
        Type::Class(own, _) if own == "java.lang.String" => matches!(result.value, Const::Str(_)).then_some(result),
        _ => None,
    }
}

/// A final primitive or String field of another source file or a class file.
fn indexed_field(context: &Context, owner: &str, field: &crate::java::types::model::Field) -> Option<Eval> {
    use crate::java::types::constant::Constant;
    use crate::java::types::guards::Value;
    Some(match context.resolver.index.field_value(owner, field)? {
        Value::Str(text) => Eval::plain(Const::Str(text)),
        Value::Small(number) => Eval {
            value: Const::Int(number),
            small: true,
        },
        Value::Num(Constant::Int(number)) => Eval::plain(Const::Int(number)),
        Value::Num(Constant::Long(number)) => Eval::plain(Const::Long(number)),
        Value::Num(Constant::Float(number)) => Eval::plain(Const::Float(number)),
        Value::Num(Constant::Double(number)) => Eval::plain(Const::Double(number)),
        Value::Num(Constant::Char(number)) => Eval::plain(Const::Char(number)),
        Value::Num(Constant::Bool(flag)) => Eval::plain(Const::Bool(flag)),
    })
}

fn name_value(context: &Context, node: Node, depth: usize) -> Option<Eval> {
    if depth > 20 {
        return None;
    }
    match node.kind() {
        "identifier" => match context.resolver.binding(node, context.text(node))? {
            Binding::Field(_, info, field) => field_value(context, &info.name, &field.name, &field.kind, depth)
                .or_else(|| indexed_field(context, &info.name, field)),
            Binding::Local(_) => local_value(context, node, depth),
        },
        "field_access" => {
            let name = context.text(node.child_by_field_name("field")?);
            match context.resolver.receiver(node.child_by_field_name("object")?)? {
                Receiver::Static(owner) => {
                    let (info, field) = context.resolver.index.field(&owner, name)?;
                    field_value(context, &info.name, name, &field.kind, depth)
                        .or_else(|| indexed_field(context, &info.name, field))
                }
                Receiver::Value(_) => None,
            }
        }
        _ => None,
    }
}

fn shadows_local(context: &Context, scope: Node, name: &str) -> bool {
    let matches_param = |param: Node| match param.kind() {
        "identifier" => context.text(param) == name,
        "formal_parameter" | "catch_formal_parameter" => param
            .child_by_field_name("name")
            .is_some_and(|written| context.text(written) == name),
        "spread_parameter" => children(param)
            .into_iter()
            .find(|part| part.kind() == "variable_declarator")
            .and_then(|decl| decl.child_by_field_name("name"))
            .is_some_and(|written| context.text(written) == name),
        _ => false,
    };
    match scope.kind() {
        "lambda_expression" => scope
            .child_by_field_name("parameters")
            .is_some_and(|params| matches_param(params) || children(params).into_iter().any(matches_param)),
        "method_declaration" | "constructor_declaration" => scope
            .child_by_field_name("parameters")
            .is_some_and(|params| children(params).into_iter().any(matches_param)),
        "catch_clause" => children(scope).into_iter().any(matches_param),
        "enhanced_for_statement" => scope
            .child_by_field_name("name")
            .is_some_and(|written| context.text(written) == name),
        _ => false,
    }
}

/// Whether a pattern inside a class body binds the name, which then hides a local from around the class.
fn binds_pattern(context: &Context, body: Node, name: &str) -> bool {
    let mut bound = false;
    walk(body, |node| {
        bound |= match node.kind() {
            "instanceof_expression" => node
                .child_by_field_name("name")
                .is_some_and(|written| context.text(written) == name),
            "type_pattern" | "record_pattern_component" => children(node)
                .into_iter()
                .any(|part| part.kind() == "identifier" && context.text(part) == name),
            _ => false,
        };
    });
    bound
}

/// A final local variable with a constant initializer.
fn local_value(context: &Context, usage: Node, depth: usize) -> Option<Eval> {
    let name = context.text(usage);
    let mut inner = usage;
    let mut crossed = Vec::new();
    while let Some(scope) = crate::engine::source::parent(inner) {
        for statement in children(scope)
            .into_iter()
            .filter(|part| part.kind() == "local_variable_declaration" && part.start_byte() < usage.start_byte())
        {
            for declarator in declarators(statement) {
                if declarator.end_byte() <= usage.start_byte()
                    && declarator
                        .child_by_field_name("name")
                        .is_some_and(|written| context.text(written) == name)
                {
                    if !has_modifier(statement, "final")
                        || crossed.iter().any(|body| binds_pattern(context, *body, name))
                    {
                        return None;
                    }
                    let value = initializer(context, declarator.child_by_field_name("value")?, depth + 1)?;
                    if statement
                        .child_by_field_name("type")
                        .is_some_and(|written| context.resolver.inferred_local(context.text(written)))
                    {
                        return Some(value);
                    }
                    let kind = context.resolver.declared_type(statement, Some(declarator))?;
                    return match kind {
                        Type::Primitive(own) => Eval::typed(own, value.value),
                        Type::Class(own, _) if own == "java.lang.String" => {
                            matches!(value.value, Const::Str(_)).then_some(value)
                        }
                        _ => None,
                    };
                }
            }
        }
        if shadows_local(context, scope, name) {
            return None;
        }
        if scope.kind() == "class_body" {
            crossed.push(scope);
            let enclosing = crate::engine::source::parent(scope);
            let local_or_anon = enclosing.is_some_and(|owner| {
                owner.kind() == "object_creation_expression"
                    || (owner.kind() == "class_declaration"
                        && crate::engine::source::parent(owner).is_some_and(|holder| {
                            !matches!(
                                holder.kind(),
                                "program" | "class_body" | "interface_body" | "enum_body_declarations"
                            )
                        }))
            });
            if !local_or_anon {
                return None;
            }
        }
        inner = scope;
    }
    None
}

fn conditional_value(context: &Context, node: Node, left: Eval, right: Eval, take_left: bool) -> Option<Eval> {
    let chosen = if take_left { &left } else { &right };
    match (&left.value, &right.value) {
        (Const::Bool(_), Const::Bool(_)) => Some(chosen.clone()),
        (Const::Str(_), Const::Str(_)) => {
            if context
                .resolver
                .type_of(node)
                .is_some_and(|kind| kind.name() != "java.lang.String")
            {
                return None;
            }
            Some(chosen.clone())
        }
        _ if left.value.rank().is_some() && right.value.rank().is_some() => {
            let fits_char = |operand: &Eval| {
                !operand.small && matches!(operand.value, Const::Int(number) if u16::try_from(number).is_ok())
            };
            if matches!((&left.value, &right.value), (Const::Char(_), Const::Char(_)))
                || (matches!(left.value, Const::Char(_)) && fits_char(&right))
                || (matches!(right.value, Const::Char(_)) && fits_char(&left))
            {
                return chosen.value.cast("char").map(Eval::plain);
            }
            if left.small && right.small {
                return Some(chosen.clone());
            }
            let target = match left.value.rank()?.max(right.value.rank()?) {
                0 => "int",
                1 => "long",
                2 => "float",
                _ => "double",
            };
            chosen.value.cast(target).map(Eval::plain)
        }
        _ => None,
    }
}

fn evaluate(context: &Context, node: Node, depth: usize) -> Option<Eval> {
    let node = unwrap(node);
    let text = context.text(node);
    match node.kind() {
        "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal" => {
            integer(text).map(Eval::plain)
        }
        "decimal_floating_point_literal" | "hex_floating_point_literal" => floating(text).map(Eval::plain),
        "true" => Some(Eval::plain(Const::Bool(true))),
        "false" => Some(Eval::plain(Const::Bool(false))),
        "character_literal" => character(text).map(Eval::plain),
        "string_literal" => literal_text(context.file, node).map(Const::Str).map(Eval::plain),
        "unary_expression" => {
            let operator = context.text(node.child_by_field_name("operator")?);
            let operand = node.child_by_field_name("operand")?;
            if operator == "-" && matches!(operand.kind(), "decimal_integer_literal") {
                let negated = format!("-{}", context.text(operand));
                if let Ok(value) = negated.trim_end_matches(['l', 'L']).replace('_', "").parse::<i64>() {
                    return Some(Eval::plain(if negated.ends_with(['l', 'L']) {
                        Const::Long(value)
                    } else {
                        Const::Int(value as i32)
                    }));
                }
            }
            unary(operator, evaluate(context, operand, depth)?.value).map(Eval::plain)
        }
        "binary_expression" => {
            let operator = context.text(node.child_by_field_name("operator")?);
            let left = evaluate(context, node.child_by_field_name("left")?, depth)?.value;
            let right = evaluate(context, node.child_by_field_name("right")?, depth)?.value;
            binary(operator, left, right).map(Eval::plain)
        }
        "ternary_expression" => {
            let Eval {
                value: Const::Bool(test),
                ..
            } = evaluate(context, node.child_by_field_name("condition")?, depth)?
            else {
                return None;
            };
            let left = evaluate(context, node.child_by_field_name("consequence")?, depth)?;
            let right = evaluate(context, node.child_by_field_name("alternative")?, depth)?;
            conditional_value(context, node, left, right, test)
        }
        "cast_expression" => {
            let kind = node.child_by_field_name("type")?;
            let value = evaluate(context, node.child_by_field_name("value")?, depth)?.value;
            match context.text(kind) {
                "String" | "java.lang.String" => matches!(value, Const::Str(_)).then_some(Eval::plain(value)),
                primitive => Eval::typed(primitive, value),
            }
        }
        "identifier" | "field_access" => name_value(context, node, depth),
        _ => None,
    }
}

/// The constant an expression stands for, when javac would fold it.
pub fn constant(context: &Context, node: Node) -> Option<Const> {
    evaluate(context, node, 0).map(|found| found.value)
}
