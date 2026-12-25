//! knip's `util/parse-args.js`: Node's `util.parseArgs` tokens (no declared options, `strict: false`) read with
//! minimist-style `string`, `boolean`, `alias` and `--` options.
use super::js::{Js, coerce, is_prototype_key};
use std::collections::VecDeque;

#[derive(Default)]
pub struct Options<'a> {
    pub string: &'a [&'a str],
    pub boolean: &'a [&'a str],
    pub alias: &'a [(&'a str, &'a [&'a str])],
    pub double_dash: bool,
}

pub struct Owned {
    pub string: Vec<String>,
    pub boolean: Vec<String>,
    pub alias: Vec<(String, Vec<String>)>,
    pub double_dash: bool,
}

impl Options<'_> {
    pub fn owned(&self) -> Owned {
        let texts = |names: &[&str]| names.iter().map(|name| (*name).to_string()).collect();
        Owned {
            string: texts(self.string),
            boolean: texts(self.boolean),
            alias: self
                .alias
                .iter()
                .map(|(key, names)| ((*key).to_string(), texts(names)))
                .collect(),
            double_dash: self.double_dash,
        }
    }
}

enum Token {
    Positional(String),
    Option {
        name: String,
        raw_name: String,
        value: Option<String>,
    },
    Terminator,
}

pub fn parse_args(argv: &[String], options: &Options) -> Option<Js> {
    parse_owned(argv, &options.owned())
}

/// The parsed object: `_`, every option under its name and aliases (dotted names nested), and `--` when asked for.
/// `None` when an input would need a JavaScript reading this port does not make.
pub fn parse_owned(argv: &[String], options: &Owned) -> Option<Js> {
    if argv.iter().any(|arg| arg.chars().any(|c| u32::from(c) > 0xFFFF)) {
        return None;
    }
    let mut strings: Vec<String> = options.string.clone();
    let mut booleans: Vec<String> = options.boolean.clone();
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    let mut canonical_of: Vec<(String, String)> = Vec::new();
    for (key, aliases) in &options.alias {
        let names: Vec<String> = std::iter::once(key.clone()).chain(aliases.iter().cloned()).collect();
        let is_string = names.iter().any(|name| strings.contains(name));
        let is_boolean = names.iter().any(|name| booleans.contains(name));
        groups.retain(|(existing, _)| existing != key);
        groups.push((key.clone(), names.clone()));
        for name in names {
            canonical_of.retain(|(alias, _)| *alias != name);
            canonical_of.push((name.clone(), key.clone()));
            if is_string {
                strings.push(name.clone());
            }
            if is_boolean {
                booleans.push(name);
            }
        }
    }
    let canonical = |name: &str| {
        canonical_of
            .iter()
            .find(|(alias, _)| alias == name)
            .map_or(name.to_string(), |(_, key)| key.clone())
    };
    let args: Vec<String> = argv
        .iter()
        .map(|arg| {
            if short_with_value(arg) {
                format!("-{arg}")
            } else {
                arg.clone()
            }
        })
        .collect();
    let tokens = tokens(args);
    let mut positionals = Vec::new();
    let mut dd = Vec::new();
    let mut store: Vec<(String, Js)> = Vec::new();
    let mut consumed = vec![false; tokens.len()];
    let mut terminated = false;
    let mut set = |name: &str, value: Js| {
        let key = canonical(name);
        match store.iter_mut().find(|(existing, _)| *existing == key) {
            None => store.push((key, value)),
            Some((_, Js::Bool(true))) if value == Js::Bool(true) => {}
            Some((_, Js::List(items))) => items.push(value),
            Some((_, previous)) => *previous = Js::List(vec![previous.clone(), value]),
        }
    };
    for index in 0..tokens.len() {
        match &tokens[index] {
            Token::Terminator => terminated = true,
            Token::Positional(value) if terminated && options.double_dash => dd.push(Js::Text(value.clone())),
            Token::Positional(value) if !consumed[index] => positionals.push(coerce(value)?),
            Token::Positional(_) => {}
            Token::Option {
                name,
                raw_name,
                value: None,
            } if raw_name.starts_with("--no-") => {
                set(&name.chars().skip(3).collect::<String>(), Js::Bool(false));
            }
            Token::Option { name, value, .. } => {
                let is_string = strings.contains(name);
                let read = |text: &str| {
                    if is_string {
                        Some(Js::Text(text.to_string()))
                    } else {
                        coerce(text)
                    }
                };
                if booleans.contains(name) {
                    set(name, Js::Bool(value.as_deref() != Some("false")));
                } else if let Some(value) = value {
                    set(name, read(value)?);
                } else if let Some(Token::Positional(next)) = tokens.get(index + 1).filter(|_| !consumed[index + 1]) {
                    consumed[index + 1] = true;
                    set(name, read(next)?);
                } else {
                    set(
                        name,
                        if is_string {
                            Js::Text(String::new())
                        } else {
                            Js::Bool(true)
                        },
                    );
                }
            }
        }
    }
    for name in &booleans {
        let key = canonical(name);
        if !store.iter().any(|(existing, _)| *existing == key) {
            store.push((key, Js::Bool(false)));
        }
    }
    let mut result = vec![("_".to_string(), Js::List(positionals))];
    for (key, value) in store {
        let names = groups
            .iter()
            .find(|(group, _)| *group == key)
            .map_or_else(|| vec![key.clone()], |(_, n)| n.clone());
        for name in names {
            let root = name.split('.').next().unwrap_or_default();
            if name.split('.').any(is_prototype_key) || root == "_" || root == "--" {
                return None;
            }
            set_nested(&mut result, &name, value.clone())?;
        }
    }
    if options.double_dash {
        set_field(&mut result, "--", Js::List(dd));
    }
    Some(Js::Object(result))
}

fn short_with_value(arg: &str) -> bool {
    let bytes = arg.as_bytes();
    bytes.len() >= 3 && bytes[0] == b'-' && bytes[1].is_ascii_alphabetic() && bytes[2] == b'='
}

fn set_field(target: &mut Vec<(String, Js)>, key: &str, value: Js) {
    match target.iter_mut().find(|(name, _)| name == key) {
        Some((_, existing)) => *existing = value,
        None => target.push((key.to_string(), value)),
    }
}

fn set_nested(target: &mut Vec<(String, Js)>, key: &str, value: Js) -> Option<()> {
    let Some((head, rest)) = key.split_once('.') else {
        set_field(target, key, value);
        return Some(());
    };
    let index = match target.iter().position(|(name, _)| name == head) {
        Some(index) => index,
        None => {
            target.push((head.to_string(), Js::Undefined));
            target.len() - 1
        }
    };
    if !matches!(target[index].1, Js::Object(_) | Js::List(_)) {
        target[index].1 = Js::Object(Vec::new());
    }
    match &mut target[index].1 {
        Js::Object(fields) => set_nested(fields, rest, value),
        _ => None,
    }
}

fn tokens(args: Vec<String>) -> Vec<Token> {
    let mut remaining: VecDeque<String> = args.into();
    let mut tokens = Vec::new();
    while let Some(arg) = remaining.pop_front() {
        let chars: Vec<char> = arg.chars().collect();
        if arg == "--" {
            tokens.push(Token::Terminator);
            tokens.extend(remaining.drain(..).map(Token::Positional));
            break;
        }
        let short = chars.len() >= 2 && chars[0] == '-' && chars[1] != '-';
        if short && chars.len() == 2 {
            tokens.push(Token::Option {
                name: chars[1].to_string(),
                raw_name: arg.clone(),
                value: None,
            });
        } else if short {
            for (offset, c) in chars[1..].iter().enumerate() {
                remaining.insert(offset, format!("-{c}"));
            }
        } else if chars.len() > 2 && arg.starts_with("--") {
            let has_value = chars[3..].contains(&'=');
            match chars[2..]
                .iter()
                .position(|&c| c == '=')
                .map(|at| at + 2)
                .filter(|_| has_value)
            {
                None => tokens.push(Token::Option {
                    name: chars[2..].iter().collect(),
                    raw_name: arg.clone(),
                    value: None,
                }),
                Some(at) => {
                    let name: String = chars[2..at].iter().collect();
                    let value = Some(chars[at + 1..].iter().collect());
                    tokens.push(Token::Option {
                        raw_name: format!("--{name}"),
                        name,
                        value,
                    });
                }
            }
        } else {
            tokens.push(Token::Positional(arg));
        }
    }
    tokens
}
