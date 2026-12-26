//! Hexadecimal floating point literals.
use super::Const;

/// The first 15 digits from the first that is not zero, as a number to scale by a power of two.
struct Mantissa {
    value: u64,
    exponent: i64,
}

impl Mantissa {
    fn of(whole: &str, fraction: &str, exponent: i64) -> Option<Self> {
        let mut found = Self { value: 0, exponent };
        let mut kept = 0usize;
        let mut sticky = false;
        let whole = whole.chars().map(|digit| (false, digit));
        for (in_fraction, digit) in whole.chain(fraction.chars().map(|digit| (true, digit))) {
            let nibble = u64::from(digit.to_digit(16)?);
            let is_kept = kept < 15;
            if is_kept {
                found.value = (found.value << 4) | nibble;
                kept += usize::from(found.value != 0);
            } else {
                sticky |= nibble != 0;
            }
            // A digit kept after the point makes the number 16 times too large, one left out before it too small.
            found.exponent = match (is_kept, in_fraction) {
                (true, true) => found.exponent.saturating_sub(4),
                (false, false) => found.exponent.saturating_add(4),
                _ => found.exponent,
            };
        }
        found.value |= u64::from(sticky);
        Some(found)
    }

    /// Scaled in steps, since one power of two may be out of range where the result is not.
    fn scaled(&self) -> f64 {
        let mut value = self.value as f64;
        let mut left = self.exponent;
        while left != 0 && value != 0.0 && value.is_finite() {
            let step = left.clamp(-1022, 1022);
            value *= f64::from_bits(((1023 + step) as u64) << 52);
            left -= step;
        }
        value
    }
}

pub fn hex_floating(body: &str, float: bool) -> Option<Const> {
    let (digits, exponent) = body.split_once(['p', 'P'])?;
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    let value = Mantissa::of(whole, fraction, exponent.parse().ok()?)?.scaled();
    Some(if float {
        Const::Float(value as f32)
    } else {
        Const::Double(value)
    })
}
