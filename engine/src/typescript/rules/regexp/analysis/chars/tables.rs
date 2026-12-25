//! refa's case folding and Unicode property tables, as `parity/regexp-refa-tables.mts` writes them from its bundle.
use super::CharSet;
use std::collections::HashMap;
use std::sync::LazyLock;

/// A case folding: for each character with case variants, its orbit (itself included, canonical first), and the
/// set of those characters, refa's `caseVarying`.
pub struct Folding {
    orbits: Vec<Vec<u32>>,
    of: HashMap<u32, usize>,
    pub varying: CharSet,
}

impl Folding {
    fn read(text: &str, max: u32) -> Folding {
        let orbits: Vec<Vec<u32>> = text
            .lines()
            .filter(|line| !line.is_empty())
            .map(|line| line.split(',').map(hex).collect())
            .collect();
        let of: HashMap<u32, usize> = orbits
            .iter()
            .enumerate()
            .flat_map(|(at, orbit)| orbit.iter().map(move |code| (*code, at)))
            .collect();
        let varying = CharSet::of_chars(max, of.keys().copied());
        Folding { orbits, of, varying }
    }

    /// `caseFolding[code]`: the characters equal to `code` ignoring case, `None` when it has no other.
    pub fn orbit(&self, code: u32) -> Option<&[u32]> {
        self.of.get(&code).map(|at| self.orbits[*at].as_slice())
    }

    pub fn canonical(&self, code: u32) -> u32 {
        self.orbit(code).map_or(code, |orbit| orbit[0])
    }

    /// `withCaseVaryingCharacters`: the set with every case variant of its characters.
    pub fn with_variants(&self, set: &CharSet) -> CharSet {
        if set.is_superset_of(&self.varying) {
            return set.clone();
        }
        let varying = set.intersect(&self.varying);
        if varying.is_empty() {
            return set.clone();
        }
        let added = varying
            .chars()
            .filter_map(|code| self.orbit(code))
            .flatten()
            .map(|code| (*code, *code));
        CharSet::of(set.max, set.ranges.iter().copied().chain(added))
    }
}

fn hex(text: &str) -> u32 {
    u32::from_str_radix(text, 16).expect("hex code point")
}

pub static UNICODE: LazyLock<Folding> =
    LazyLock::new(|| Folding::read(include_str!("data/folding-unicode.txt"), 0x10ffff));
pub static UTF16: LazyLock<Folding> = LazyLock::new(|| Folding::read(include_str!("data/folding-utf16.txt"), 0xffff));

struct Properties {
    aliases: HashMap<(&'static str, &'static str), &'static str>,
    sets: HashMap<(&'static str, &'static str), &'static str>,
}

static PROPERTIES: LazyLock<Properties> = LazyLock::new(|| {
    let mut properties = Properties {
        aliases: HashMap::new(),
        sets: HashMap::new(),
    };
    for line in include_str!("data/properties.tsv").lines() {
        match line.split('\t').collect::<Vec<_>>().as_slice() {
            ["=", kind, alias, key] => {
                properties.aliases.insert((kind, alias), key);
            }
            [kind, key, ranges] => {
                properties.sets.insert((kind, key), ranges);
            }
            _ => {}
        }
    }
    properties
});

static CACHE: LazyLock<std::sync::Mutex<HashMap<String, Option<CharSet>>>> = LazyLock::new(Default::default);

fn ranges(text: &str) -> CharSet {
    let range = |run: &str| match run.split_once('-') {
        Some((low, high)) => (hex(low), hex(high)),
        None => (hex(run), hex(run)),
    };
    CharSet::of(0x10ffff, text.split(',').filter(|run| !run.is_empty()).map(range))
}

/// refa's characters of `\p{name=value}` or `\p{name}`; `None` where refa throws, for a property it does not know.
pub fn property(name: &str, value: Option<&str>) -> Option<CharSet> {
    let key = format!("{name}={}", value.unwrap_or(""));
    if let Some(known) = CACHE.lock().ok().and_then(|cache| cache.get(&key).cloned()) {
        return known;
    }
    let found = lookup(name, value);
    if let Ok(mut cache) = CACHE.lock() {
        cache.insert(key, found.clone());
    }
    found
}

fn lookup(name: &str, value: Option<&str>) -> Option<CharSet> {
    let tables = &*PROPERTIES;
    let set = |kind: &str, key: &str| tables.sets.get(&(kind, key)).map(|text| ranges(text));
    let Some(value) = value else {
        if let Some(key) = tables.aliases.get(&("binary", name)) {
            return set("binary", key);
        }
        return set("gc", tables.aliases.get(&("gc", name))?);
    };
    let (aliases, kind) = match name {
        "General_Category" | "gc" => ("gc", "gc"),
        "Script" | "sc" => ("script", "sc"),
        "Script_Extensions" | "scx" => ("script", "scx"),
        _ => return None,
    };
    set(kind, tables.aliases.get(&(aliases, value))?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn tables_hold_refa_foldings_and_properties() {
        assert_eq!(super::UNICODE.orbit(0x4b), Some(&[0x4b, 0x6b, 0x212a][..]));
        assert_eq!(super::UTF16.orbit(0x4b), Some(&[0x4b, 0x6b][..]));
        assert_eq!(super::UNICODE.canonical(0x6b), 0x4b);
        let digit = super::property("General_Category", Some("Nd")).expect("Nd");
        assert!(digit.has(0x30) && !digit.has(0x41));
        assert!(super::property("ASCII", None).is_some_and(|ascii| ascii.ranges == vec![(0, 0x7f)]));
        assert!(super::property("Script", Some("Kawi")).is_none());
    }
}
