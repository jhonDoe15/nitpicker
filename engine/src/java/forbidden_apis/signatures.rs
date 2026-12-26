//! The signatures file in forbiddenapis' format (`Signatures`): classes, methods (`#name(types)` or `#name(**)`) and
//! fields (`#name`), each with the message of its `@defaultMessage` or its own `@ message`. A signature is resolved
//! against the classes it names, as the tool does: a method signature stands for every method of that name and
//! argument types, a class that is not there makes the file fail before `@ignoreUnresolvable` and is skipped after.
use super::lookup::Classes;
use std::collections::HashMap;

type Parsed<T> = Result<T, String>;

#[derive(Default)]
pub struct Signatures {
    classes: HashMap<String, String>,
    methods: HashMap<String, Vec<(String, String, String)>>,
    fields: HashMap<String, Vec<(String, String)>>,
}

impl Signatures {
    pub fn class(&self, internal: &str) -> Option<&str> {
        self.classes.get(internal).map(String::as_str)
    }

    pub fn method(&self, owner: &str, name: &str, desc: &str) -> Option<&str> {
        let listed = self.methods.get(owner)?;
        listed
            .iter()
            .find(|(known, known_desc, _)| known == name && known_desc == desc)
            .map(|(_, _, printout)| printout.as_str())
    }

    pub fn field(&self, owner: &str, name: &str) -> Option<&str> {
        self.fields
            .get(owner)?
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, printout)| printout.as_str())
    }

    pub fn is_empty(&self) -> bool {
        self.classes.is_empty() && self.methods.is_empty() && self.fields.is_empty()
    }

    fn put_method(&mut self, owner: &str, name: &str, desc: &str, printout: &str) {
        let listed = self.methods.entry(owner.to_string()).or_default();
        listed.retain(|(known, known_desc, _)| !(known == name && known_desc == desc));
        listed.push((name.to_string(), desc.to_string(), printout.to_string()));
    }

    fn put_field(&mut self, owner: &str, name: &str, printout: &str) {
        let listed = self.fields.entry(owner.to_string()).or_default();
        listed.retain(|(known, _)| known != name);
        listed.push((name.to_string(), printout.to_string()));
    }
}

struct Reading {
    message: Option<String>,
    fail_when_unresolved: bool,
    ignore_missing_classes: bool,
}

fn primitive(name: &str) -> Option<&'static str> {
    Some(match name {
        "boolean" => "Z",
        "byte" => "B",
        "char" => "C",
        "short" => "S",
        "int" => "I",
        "long" => "J",
        "float" => "F",
        "double" => "D",
        "void" => "V",
        _ => return None,
    })
}

fn descriptor_of(written: &str) -> String {
    let element = written.trim_end_matches("[]");
    let dimensions = (written.len() - element.len()) / 2;
    let kind = primitive(element).map_or_else(|| format!("L{};", element.replace('.', "/")), String::from);
    format!("{}{kind}", "[".repeat(dimensions))
}

/// The argument descriptors of `name(type, type)`, as ASM's `Method.getMethod("void " + signature, true)` reads it.
fn arguments_of(member: &str) -> Parsed<(String, Vec<String>)> {
    let open = member.find('(').ok_or("invalid method signature")?;
    let close = member.find(')').ok_or("invalid method signature")?;
    let inside = member.get(open + 1..close).ok_or("invalid method signature")?.trim();
    let arguments = if inside.is_empty() {
        Vec::new()
    } else {
        inside.split(',').map(|part| descriptor_of(part.trim())).collect()
    };
    Ok((member[..open].trim().to_string(), arguments))
}

fn wildcard(rest: &str) -> bool {
    let inside = rest.strip_prefix('(').and_then(|rest| rest.strip_suffix(')'));
    inside.is_some_and(|inside| inside.trim() == "**")
}

fn argument_part(desc: &str) -> &str {
    &desc[1..desc.find(')').unwrap_or(1)]
}

fn unresolved(reading: &Reading, what: &str, signature: &str) -> Parsed<()> {
    if reading.fail_when_unresolved {
        return Err(format!("{what} while parsing signature: {signature}"));
    }
    Ok(())
}

fn add(signatures: &mut Signatures, classes: &Classes, line: &str, reading: &Reading) -> Parsed<()> {
    let (signature, message) = match line.find('@') {
        Some(at) => (line[..at].trim(), Some(line[at + 1..].trim().to_string())),
        None => (line, reading.message.clone()),
    };
    let printout = match message.filter(|message| !message.is_empty()) {
        Some(message) => format!("{signature} [{message}]"),
        None => signature.to_string(),
    };
    let class = signature.split_once('#').map_or(signature, |(class, _)| class);
    if class.contains(['*', '?']) {
        return Err(format!("class patterns are not read: {signature}"));
    }
    let Some(meta) = classes.meta(&class.replace('.', "/")) else {
        if reading.ignore_missing_classes {
            return Ok(());
        }
        return unresolved(reading, &format!("Class '{class}' not found on classpath"), signature);
    };
    match signature.split_once('#') {
        None => {
            signatures.classes.insert(meta.name.to_string(), printout);
        }
        Some((_, method)) if method.contains('(') => {
            let (name, wanted) = method_of(signature, method)?;

            let found: Vec<_> = meta
                .methods_named(&name)
                .filter(|desc| wanted.as_deref().is_none_or(|wanted| argument_part(desc) == wanted))
                .collect();
            if found.is_empty() {
                return unresolved(reading, "Method not found", signature);
            }
            for desc in found {
                signatures.put_method(&meta.name, &name, desc, &printout);
            }
        }
        Some((_, field)) if meta.has_field(field) => signatures.put_field(&meta.name, field, &printout),
        Some(_) => return unresolved(reading, "Field not found", signature),
    }
    Ok(())
}

/// The name of a method signature and the argument types it wants, `None` for any.
fn method_of(signature: &str, member: &str) -> Parsed<(String, Option<String>)> {
    let open = member.find('(').ok_or("invalid method signature")?;
    if open == 0 {
        return Err(format!("Invalid method signature (method name missing): {signature}"));
    }
    if wildcard(&member[open..]) {
        return Ok((member[..open].trim().to_string(), None));
    }
    let (name, arguments) = arguments_of(member)?;
    Ok((name, Some(arguments.concat())))
}

pub fn parse(text: &str, classes: &Classes) -> Parsed<Signatures> {
    let mut signatures = Signatures::default();
    let mut reading = Reading {
        message: None,
        fail_when_unresolved: true,
        ignore_missing_classes: false,
    };
    for line in text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        if let Some(message) = line.strip_prefix("@defaultMessage ") {
            reading.message = Some(message.trim().to_string()).filter(|message| !message.is_empty());
        } else if line == "@ignoreUnresolvable" {
            reading.fail_when_unresolved = false;
        } else if line == "@ignoreMissingClasses" {
            reading.ignore_missing_classes = true;
        } else if line.starts_with('@') {
            return Err(format!("Invalid line in signature file: {line}"));
        } else {
            add(&mut signatures, classes, line, &reading)?;
        }
    }
    Ok(signatures)
}
