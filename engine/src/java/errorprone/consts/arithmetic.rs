//! The value of a binary operator on two constants.
use super::{Const, promoted};
use crate::java::types::constant::joined;

pub fn binary(operator: &str, left: &Const, right: &Const) -> Option<Const> {
    match (left, right) {
        (Const::Str(_), _) | (_, Const::Str(_)) if operator == "+" => {
            joined(&left.shown(), &right.shown()).map(Const::Str)
        }
        (Const::Str(a), Const::Str(b)) => equality(operator, a, b),
        (Const::Bool(a), Const::Bool(b)) => match operator {
            "&&" | "&" => Some(Const::Bool(*a && *b)),
            "||" | "|" => Some(Const::Bool(*a || *b)),
            "^" => Some(Const::Bool(a != b)),
            _ => equality(operator, a, b),
        },
        _ if matches!(operator, "<<" | ">>" | ">>>") => shifted(operator, promoted(left.clone()), right.as_i64()?),
        _ => numeric(operator, left, right),
    }
}

fn numeric(operator: &str, left: &Const, right: &Const) -> Option<Const> {
    let rank = left.rank()?.max(right.rank()?);
    if rank >= 2 {
        let (left, right) = (left.as_f64()?, right.as_f64()?);
        let number = |value: f64| match rank {
            2 => Const::Float(value as f32),
            _ => Const::Double(value),
        };
        return compared(operator, &left, &right).or_else(|| floating(operator, left, right).map(number));
    }
    let (left, right) = (left.as_i64()?, right.as_i64()?);
    let number = |value: i64| match rank {
        0 => Const::Int(value as i32),
        _ => Const::Long(value),
    };
    compared(operator, &left, &right).or_else(|| whole(operator, left, right).map(number))
}

fn equality<T: PartialEq>(operator: &str, left: &T, right: &T) -> Option<Const> {
    match operator {
        "==" => Some(Const::Bool(left == right)),
        "!=" => Some(Const::Bool(left != right)),
        _ => None,
    }
}

fn compared<T: PartialOrd>(operator: &str, left: &T, right: &T) -> Option<Const> {
    match operator {
        "<" => Some(Const::Bool(left < right)),
        ">" => Some(Const::Bool(left > right)),
        "<=" => Some(Const::Bool(left <= right)),
        ">=" => Some(Const::Bool(left >= right)),
        _ => equality(operator, left, right),
    }
}

fn shifted(operator: &str, value: Const, amount: i64) -> Option<Const> {
    let (by, long_by) = ((amount & 31) as u32, (amount & 63) as u32);
    Some(match (value, operator) {
        (Const::Int(number), "<<") => Const::Int(number << by),
        (Const::Int(number), ">>") => Const::Int(number >> by),
        (Const::Int(number), _) => Const::Int(((number as u32) >> by) as i32),
        (Const::Long(number), "<<") => Const::Long(number << long_by),
        (Const::Long(number), ">>") => Const::Long(number >> long_by),
        (Const::Long(number), _) => Const::Long(((number as u64) >> long_by) as i64),
        _ => return None,
    })
}

/// An `int` result is the lower half of this one.
fn whole(operator: &str, left: i64, right: i64) -> Option<i64> {
    Some(match operator {
        "+" => left.wrapping_add(right),
        "-" => left.wrapping_sub(right),
        "*" => left.wrapping_mul(right),
        "/" if right != 0 => left.wrapping_div(right),
        "%" if right != 0 => left.wrapping_rem(right),
        "&" => left & right,
        "|" => left | right,
        "^" => left ^ right,
        _ => return None,
    })
}

fn floating(operator: &str, left: f64, right: f64) -> Option<f64> {
    Some(match operator {
        "+" => left + right,
        "-" => left - right,
        "*" => left * right,
        "/" => left / right,
        "%" => left % right,
        _ => return None,
    })
}
