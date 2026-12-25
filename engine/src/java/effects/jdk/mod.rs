//! How `java.util.HashMap` and `HashSet` iterate, for the rows whose order follows such a map in the Java pass:
//! by bucket of the spread hash code, then in insertion order. Only maps that are filled and never emptied, with
//! fewer than eight keys in one bucket, are modelled.

/// Java's `String.hashCode`.
pub fn string_hash(text: &str) -> i32 {
    text.encode_utf16()
        .fold(0i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit)))
}

/// The table size of a `HashMap` that got `count` keys, one at a time, from the default capacity.
fn capacity(count: usize) -> usize {
    let mut capacity = 16;
    while count * 4 > capacity * 3 {
        capacity *= 2;
    }
    capacity
}

/// The positions of `hashes` (in insertion order, one per distinct key) in the order the map iterates them.
pub fn order(hashes: &[i32]) -> Vec<usize> {
    let mask = capacity(hashes.len()) - 1;
    let bucket = |hash: i32| ((hash ^ ((hash as u32) >> 16) as i32) as u32 as usize) & mask;
    let mut positions: Vec<usize> = (0..hashes.len()).collect();
    positions.sort_by_key(|position| bucket(hashes[*position]));
    positions
}

/// Items keyed by text, in the order a `HashMap<String, _>` that got them in this order iterates them.
pub fn by_text<T>(items: Vec<(String, T)>) -> Vec<(String, T)> {
    let hashes: Vec<i32> = items.iter().map(|(key, _)| string_hash(key)).collect();
    let mut slots: Vec<Option<(String, T)>> = items.into_iter().map(Some).collect();
    order(&hashes)
        .into_iter()
        .filter_map(|position| slots[position].take())
        .collect()
}

/// Items keyed by a small number, in the order a `HashMap<Integer, _>` iterates them.
pub fn by_number<T>(items: Vec<(usize, T)>) -> Vec<(usize, T)> {
    let hashes: Vec<i32> = items.iter().map(|(key, _)| *key as i32).collect();
    let mut slots: Vec<Option<(usize, T)>> = items.into_iter().map(Some).collect();
    order(&hashes)
        .into_iter()
        .filter_map(|position| slots[position].take())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_and_orders_like_java() {
        assert_eq!(string_hash("hello"), 99162322);
        assert_eq!(string_hash("polygenelubricants"), i32::MIN);
        let keys: Vec<usize> = by_number(vec![(17, ()), (1, ()), (0, ())])
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        assert_eq!(keys, [0, 17, 1]);
        let texts = by_text(vec![("b".to_string(), 1), ("a".to_string(), 2)]);
        assert_eq!(texts.iter().map(|(key, _)| key.as_str()).collect::<String>(), "ab");
    }

    #[test]
    fn maps_case_one_utf16_unit_at_a_time() {
        assert_eq!(
            (lower('\u{130}'), lower('A'), lower('\u{10400}')),
            ('i', 'a', '\u{10400}')
        );
        assert_eq!(
            (
                upper('\u{1FB3}'),
                upper('\u{1F80}'),
                upper('\u{DF}'),
                upper('\u{10428}')
            ),
            ('\u{1FBC}', '\u{1F88}', '\u{DF}', '\u{10428}')
        );
        assert_eq!(upper('a'), 'A');
    }
}

/// Java's `Character.toLowerCase(char)`: the simple mapping of one UTF-16 unit, so a character outside the Basic
/// Multilingual Plane (two units) stays as it is.
pub fn lower(letter: char) -> char {
    if letter as u32 > 0xFFFF {
        return letter;
    }
    if letter == '\u{130}' {
        return 'i';
    }
    let mut mapped = letter.to_lowercase();
    match (mapped.next(), mapped.next()) {
        (Some(single), None) => single,
        _ => letter,
    }
}

/// Java's `Character.toUpperCase(char)`: the simple mapping of one UTF-16 unit. Where the full mapping has more than
/// one character, only the Greek letters with a subscript iota have a simple mapping (to their capital forms).
pub fn upper(letter: char) -> char {
    let code = letter as u32;
    if code > 0xFFFF {
        return letter;
    }
    let iota = match code {
        0x1F80..=0x1F87 | 0x1F90..=0x1F97 | 0x1FA0..=0x1FA7 => Some(code + 8),
        0x1FB3 | 0x1FC3 | 0x1FF3 => Some(code + 9),
        _ => None,
    };
    if let Some(capital) = iota.and_then(char::from_u32) {
        return capital;
    }
    let mut mapped = letter.to_uppercase();
    match (mapped.next(), mapped.next()) {
        (Some(single), None) => single,
        _ => letter,
    }
}
