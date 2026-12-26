//! `Duration.parse`: which texts it refuses, and with which message.
use super::super::jdk_parse::digit;
use super::{ascii_is, digit_count, number, sign, signed_digits, whole};

const FAILED: &str = "DateTimeParseException: Text cannot be parsed to a Duration";
const MINUS: u16 = b'-' as u16;
/// The groups of a duration, with how many seconds one of each is.
const GROUPS: [(&str, i128); 4] = [("days", 86_400), ("hours", 3600), ("minutes", 60), ("seconds", 1)];
const NANOS: i128 = 1_000_000_000;

type Range = (usize, usize);

/// Where the parts of a duration stand in its text.
#[derive(Default)]
struct Parts {
    /// Days, hours, minutes and seconds.
    groups: [Option<Range>; 4],
    fraction: Option<Range>,
}

fn fits(value: i128) -> bool {
    i64::try_from(value).is_ok()
}

impl Parts {
    /// The parts of a text that has the form of a duration.
    fn of(text: &[u16]) -> Option<Self> {
        let mut parts = Self::default();
        let mut at = usize::from(sign(text.first()));
        if !text.get(at).is_some_and(|unit| ascii_is(*unit, b'P')) {
            return None;
        }
        at = parts.group(text, at + 1, 0, b'D');
        if text.get(at).is_some_and(|unit| ascii_is(*unit, b'T')) {
            let time = at;
            at = parts.group(text, at + 1, 1, b'H');
            at = parts.group(text, at, 2, b'M');
            at = parts.seconds(text, at);
            if at == time + 1 && text[time] == u16::from(b'T') {
                return None;
            }
        }
        (at == text.len() && parts.groups.iter().any(Option::is_some)).then_some(parts)
    }

    /// Reads a group that ends in `letter`, if there is one, and says where the text goes on.
    fn group(&mut self, text: &[u16], at: usize, slot: usize, letter: u8) -> usize {
        let Some((start, end, next)) = number(text, at, letter) else {
            return at;
        };
        self.groups[slot] = Some((start, end));
        next
    }

    fn seconds(&mut self, text: &[u16], at: usize) -> usize {
        let (digits, end) = signed_digits(text, at);
        if end == digits {
            return at;
        }
        let fraction = fraction(text, end);
        let close = fraction.map_or(end, |(_, close)| close);
        if !text.get(close).is_some_and(|unit| ascii_is(*unit, b'S')) {
            return at;
        }
        self.groups[3] = Some((at, end));
        self.fraction = fraction;
        close + 1
    }

    /// The seconds of all groups, or why they are too many.
    fn whole_seconds(&self, text: &[u16]) -> Result<i128, String> {
        let mut values = [0i128; 4];
        for (slot, range) in self.groups.iter().enumerate() {
            let Some(range) = range else { continue };
            let (label, scale) = GROUPS[slot];
            values[slot] = whole(text, *range, i128::from(i64::MAX))
                .map(|value| value * scale)
                .filter(|value| fits(*value))
                .ok_or_else(|| format!("{FAILED}: {label}"))?;
        }
        let mut total = 0;
        for value in values.iter().rev() {
            total += value;
            if !fits(total) {
                return Err(format!("{FAILED}: overflow"));
            }
        }
        Ok(total)
    }

    /// The nanoseconds of the fraction, with the sign of the seconds before it.
    fn nanos(&self, text: &[u16]) -> i128 {
        let Some((start, end)) = self.fraction else { return 0 };
        let digits = text[start..end].iter().map(|unit| digit(*unit).unwrap_or(0));
        let padded = digits.chain(std::iter::repeat_n(0, 9 - (end - start)));
        let nanos = padded.fold(0, |nanos, digit| nanos * 10 + i128::from(digit));
        let is_negative = self.groups[3].is_some_and(|(start, _)| text[start] == MINUS);
        if is_negative { -nanos } else { nanos }
    }
}

/// Up to nine digits after a `.` or `,` at `at`.
fn fraction(text: &[u16], at: usize) -> Option<Range> {
    let mark = *text.get(at)?;
    if mark != u16::from(b'.') && mark != u16::from(b',') {
        return None;
    }
    let count = digit_count(&text[at + 1..]);
    (count <= 9).then_some((at + 1, at + 1 + count))
}

pub fn duration(text: &[u16]) -> Option<String> {
    let Some(parts) = Parts::of(text) else {
        return Some(FAILED.into());
    };
    let total = match parts.whole_seconds(text) {
        Ok(total) => total,
        Err(problem) => return Some(problem),
    };
    let all = total * NANOS + parts.nanos(text);
    let is_negated = text.first() == Some(&MINUS);
    let is_whole = fits(all.div_euclid(NANOS)) && (!is_negated || fits((-all).div_euclid(NANOS)));
    (!is_whole).then(|| format!("{FAILED}: overflow"))
}
