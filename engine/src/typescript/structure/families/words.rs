//! Names and paths as words, so that `goAnalyzer` in `go/go-analyzer.ts` and `rustAnalyzer` in `rust/` compare equal.
use rustc_hash::{FxHashMap, FxHashSet};

/// The words of a camel case, snake case or kebab case name in lower case: runs of capitals (without one that starts
/// the next word), words with or without a capital, and numbers.
pub fn name_words(name: &str) -> Vec<String> {
    let bytes = name.as_bytes();
    let run = |from: usize, is: fn(&u8) -> bool| from + bytes[from..].iter().take_while(|byte| is(byte)).count();
    let mut words = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let capitals = run(at, u8::is_ascii_uppercase);
        let lower = run(capitals, u8::is_ascii_lowercase);
        let end = match (capitals - at, lower - capitals) {
            (0, 0) => run(at, u8::is_ascii_digit),
            (0 | 1, _) => lower,
            (_, 0) => capitals,
            _ => capitals - 1,
        };
        if end > at {
            words.push(name[at..end].to_ascii_lowercase());
        }
        at = end.max(at + 1);
    }
    words
}

/// The words of a module's path without its extension.
pub fn path_words(path: &str) -> Vec<String> {
    let bare = path.rfind('.').map_or(path, |dot| &path[..dot]);
    let mut seen = FxHashSet::default();
    let words = bare.split('/').flat_map(name_words);
    words.filter(|word| seen.insert(word.clone())).collect()
}

/// What a definition may be called in the other modules of a family: its name, and its name without a word of the path.
pub fn member_keys(name: &str, path: &[String]) -> Vec<String> {
    let words = name_words(name);
    let mut keys = vec![words.join("-")];
    for (index, word) in words.iter().enumerate() {
        if words[..index].contains(word) || !path.contains(word) {
            continue;
        }
        let kept: Vec<&str> = words
            .iter()
            .filter(|other| *other != word)
            .map(String::as_str)
            .collect();
        let key = kept.join("-");
        if !kept.is_empty() && !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// A token with the numbers of its words, for the tokens that have words: identifiers and string literals.
struct Token {
    text: u32,
    words: Vec<u32>,
    is_string: bool,
}

/// Numbers for texts and tokens, equal numbers for equal ones.
#[derive(Default)]
pub struct Texts {
    texts: Vec<String>,
    numbers: FxHashMap<String, u32>,
    tokens: Vec<Token>,
    token_numbers: FxHashMap<String, u32>,
}

fn is_identifier(token: &str) -> bool {
    let is_name = |byte: &u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$');
    !token.is_empty() && !token.as_bytes()[0].is_ascii_digit() && token.as_bytes().iter().all(is_name)
}

/// The text of a string literal token, which is written as the number of its syntax kind, a colon and the text.
pub fn string_text(token: &str) -> Option<&str> {
    let (kind, text) = token.split_once(':')?;
    (!kind.is_empty() && kind.bytes().all(|byte| byte.is_ascii_digit())).then_some(text)
}

fn joined(words: &[&str]) -> String {
    if words.is_empty() {
        "$".to_string()
    } else {
        words.join("-")
    }
}

impl Texts {
    pub fn text(&mut self, text: &str) -> u32 {
        if let Some(number) = self.numbers.get(text) {
            return *number;
        }
        let number = self.texts.len() as u32;
        self.texts.push(text.to_string());
        self.numbers.insert(text.to_string(), number);
        number
    }

    pub fn token(&mut self, token: &str) -> u32 {
        if let Some(number) = self.token_numbers.get(token) {
            return *number;
        }
        let text = string_text(token);
        let is_name = text.is_none() && is_identifier(token);
        let named = if is_name { token } else { text.unwrap_or("") };
        let words = name_words(named);
        let own = if is_name {
            joined(&words.iter().map(String::as_str).collect::<Vec<_>>())
        } else {
            token.to_string()
        };
        let read = Token {
            text: self.text(&own),
            words: words.iter().map(|word| self.text(word)).collect(),
            is_string: text.is_some(),
        };
        let number = self.tokens.len() as u32;
        self.tokens.push(read);
        self.token_numbers.insert(token.to_string(), number);
        number
    }

    /// The text of a token as another module may write it: without the words that only the path of its own module has.
    pub fn neutral(&mut self, token: u32, own: &[u32]) -> u32 {
        let Token { text, words, is_string } = &self.tokens[token as usize];
        if !words.iter().any(|word| own.contains(word)) {
            return *text;
        }
        let kept: Vec<&str> = words
            .iter()
            .filter(|word| !own.contains(word))
            .map(|word| self.texts[*word as usize].as_str())
            .collect();
        let prefix = if *is_string { "string:" } else { "" };
        let neutral = format!("{prefix}{}", joined(&kept));
        self.text(&neutral)
    }
}
