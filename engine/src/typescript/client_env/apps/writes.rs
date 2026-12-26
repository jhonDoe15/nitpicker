//! What the code itself puts into the environment before it reads it.
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

/// `=`, `||=` and the like, but no comparison and no arrow.
const SET: &str = r"\s*(?:\|\||&&|\?\?)?=(?:[^=>]|$)";
static NAMED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r#"\benv(?:\.(\w+)|\[['"](\w+)['"]\]){SET}"#)).expect("pattern"));
static ANY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?m)\bprocess\.env(?:\[[^\]\n]*\w[^\]'\x22\n]*\])?{SET}|\bObject\.assign\(\s*process\.env\b|\bloadEnvConfig\("
    ))
    .expect("pattern")
});
static PROCESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"\b(?:window|globalThis|self|global)(?:\s+as\s+[^)\n]+)?\)*(?:\.process|\[['"]process['"]\])(?:\.env)?{SET}"#
    ))
    .expect("pattern")
});

#[derive(Default)]
pub struct Writes {
    names: HashSet<String>,
    /// Names that the text does not show.
    any: bool,
    /// The code gives the browser a `process` of its own.
    pub process: bool,
}

impl Writes {
    pub fn of(text: &str) -> Writes {
        if !text.contains("env") && !text.contains("process") {
            return Writes::default();
        }
        let names = NAMED
            .captures_iter(text)
            .filter_map(|found| found.get(1).or(found.get(2)));
        Writes {
            names: names.map(|name| name.as_str().to_string()).collect(),
            any: ANY.is_match(text),
            process: PROCESS.is_match(text),
        }
    }

    /// What the modules of an app do together. Names that one of them does not show stay its own.
    pub fn join(mut self, other: Writes) -> Writes {
        self.names.extend(other.names);
        self.process |= other.process;
        self
    }

    pub fn fills(&self, name: &str) -> bool {
        self.any || self.names.contains(name)
    }
}
