//! Names of functions that turn values into each other, such as `encode` and `decode`, for the rules on TypeScript and
//! on Java and Kotlin.
#[cfg(test)]
mod tests;

const DIRECTIONS: [[&str; 2]; 12] = [
    ["to", "from"],
    ["dumps", "loads"],
    ["dump", "load"],
    ["encode", "decode"],
    ["serialize", "deserialize"],
    ["serialise", "deserialise"],
    ["marshal", "unmarshal"],
    ["parse", "format"],
    ["pack", "unpack"],
    ["encrypt", "decrypt"],
    ["compress", "decompress"],
    ["escape", "unescape"],
];

#[derive(Clone)]
pub struct Member<T> {
    pub name: String,
    pub line: u32,
    pub value: T,
}

pub struct Pair<'m, T> {
    pub earlier: &'m Member<T>,
    pub later: &'m Member<T>,
    pub inner: &'m Member<T>,
    pub outer: &'m Member<T>,
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit()
}

/// The matches of `/[A-Z]+(?![a-z])|[A-Z]?[a-z0-9]+/gu` in one part of a name.
fn part_words(part: &str, words: &mut Vec<String>) {
    let bytes = part.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let start = index;
        if bytes[index].is_ascii_uppercase() {
            let mut upper = index;
            while upper < bytes.len() && bytes[upper].is_ascii_uppercase() {
                upper += 1;
            }
            let lower_next = bytes.get(upper).is_some_and(u8::is_ascii_lowercase);
            if !lower_next {
                words.push(part[start..upper].to_lowercase());
                index = upper;
                continue;
            }
            if upper - start > 1 {
                words.push(part[start..upper - 1].to_lowercase());
                index = upper - 1;
                continue;
            }
            index += 1;
        }
        if index < bytes.len() && is_word(bytes[index]) {
            while index < bytes.len() && is_word(bytes[index]) {
                index += 1;
            }
            words.push(part[start..index].to_lowercase());
        } else if index == start {
            index += part[index..].chars().next().map_or(1, char::len_utf8);
        }
    }
}

fn words_of(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    for part in name.split('_') {
        part_words(part, &mut words);
    }
    words
}

fn direction_of(name: &str) -> Option<(String, usize, usize)> {
    let words = words_of(name);
    let (first, rest) = words.split_first()?;
    let index = DIRECTIONS.iter().position(|verbs| verbs.contains(&first.as_str()))?;
    let verbs = DIRECTIONS[index];
    let joined = rest.join("_");
    if verbs[0] == "to" && (rest.is_empty() || joined == "string") {
        return None;
    }
    let side = verbs.iter().position(|verb| verb == first)?;
    Some((format!("{index}:{joined}"), side, index))
}

fn described<'m, T>(first: &'m Member<T>, second: &'m Member<T>, direction: usize) -> Pair<'m, T> {
    let inner = if DIRECTIONS[direction][0] == "parse" {
        second
    } else {
        first
    };
    let outer = if std::ptr::eq(inner, first) { second } else { first };
    let (earlier, later) = if second.line < first.line {
        (second, first)
    } else {
        (first, second)
    };
    Pair {
        earlier,
        later,
        inner,
        outer,
    }
}

/// The inverse pairs among the members, in the order their first side was met.
pub fn round_trip_pairs<T>(members: &[Member<T>]) -> Vec<Pair<'_, T>> {
    let mut sides: Vec<(String, usize, [Option<&Member<T>>; 2])> = Vec::new();
    for member in members {
        let Some((key, side, direction)) = direction_of(&member.name) else {
            continue;
        };
        let position = if let Some(position) = sides.iter().position(|(known, _, _)| *known == key) {
            position
        } else {
            sides.push((key, direction, [None, None]));
            sides.len() - 1
        };
        sides[position].2[side].get_or_insert(member);
    }
    sides
        .into_iter()
        .filter_map(|(_, direction, pair)| match pair {
            [Some(first), Some(second)] => Some(described(first, second, direction)),
            _ => None,
        })
        .collect()
}
