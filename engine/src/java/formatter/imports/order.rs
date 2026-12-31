use crate::java::formatter::input::{Input, Kind, newlines};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Static,
    Normal,
}

struct Import {
    group: Group,
    name: String,
    /// The line break and the line comments behind it.
    trailing: String,
}

impl Import {
    fn root(&self) -> &str {
        self.name.split('.').next().unwrap_or_default()
    }

    fn is_android(&self) -> bool {
        let roots = ["android.", "androidx.", "dalvik.", "libcore.", "com.android."];
        roots.iter().any(|root| self.name.starts_with(root))
    }

    /// Android, then others, then Java.
    fn origin(&self) -> usize {
        match self.root() {
            _ if self.is_android() => 0,
            "java" | "javax" => 2,
            _ => 1,
        }
    }

    fn key(&self, is_aosp: bool) -> (Group, usize, Vec<u16>) {
        (
            self.group,
            if is_aosp { self.origin() } else { 0 },
            self.name.encode_utf16().collect(),
        )
    }

    fn is_apart(&self, before: &Self, is_aosp: bool) -> bool {
        let is_from_android = before.is_android() && !self.is_android();
        before.group != self.group || is_aosp && (is_from_android || before.root() != self.root())
    }
}

struct Reader<'i, 't> {
    input: &'i Input<'t>,
    at: usize,
}

impl<'t> Reader<'_, 't> {
    fn is(&self, kind: Kind) -> bool {
        self.input.toks.get(self.at).is_some_and(|tok| tok.kind == kind)
    }

    fn text(&self) -> &'t str {
        self.input.toks.get(self.at).map_or("", |_| self.input.of(self.at))
    }

    fn take(&mut self) -> &'t str {
        let text = self.text();
        self.at += 1;
        text
    }

    fn take_if(&mut self, kind: Kind) -> &'t str {
        if self.is(kind) { self.take() } else { "" }
    }

    fn semicolons(&mut self) {
        while self.text() == ";" {
            self.at += 1;
        }
    }

    fn name(&mut self) -> Option<String> {
        let mut name = String::new();
        loop {
            let is_star = !name.is_empty() && self.text() == "*";
            (is_star || self.is(Kind::Word)).then_some(())?;
            name.push_str(self.take());
            if is_star || self.text() != "." {
                return Some(name);
            }
            name.push_str(self.take());
        }
    }

    fn import(&mut self) -> Option<Import> {
        self.at += 1;
        self.take_if(Kind::Space);
        let mut group = Group::Normal;
        if self.text() == "static" {
            group = Group::Static;
            self.at += 1;
            self.take_if(Kind::Space);
        }
        let name = self.name()?;
        self.take_if(Kind::Space);
        (self.text() == ";").then_some(())?;
        self.semicolons();
        let mut trailing = self.take_if(Kind::Space).to_string();
        trailing.push_str(self.take_if(Kind::Newline));
        while self.is(Kind::LineComment) {
            trailing.push_str(self.take());
            trailing.push_str(self.take_if(Kind::Newline));
        }
        self.semicolons();
        Some(Import { group, name, trailing })
    }
}

/// The text with its imports in order; nothing when comments or code stand between them.
pub fn ordered(input: &Input, is_aosp: bool) -> Option<String> {
    let is_mark = |at: &usize| {
        input.toks[*at].kind == Kind::Word && matches!(input.of(*at), "import" | "class" | "interface" | "enum")
    };
    let next_import = |start: usize| {
        (start..input.toks.len())
            .find(is_mark)
            .filter(|at| input.of(*at) == "import")
    };
    let Some(first) = next_import(0) else {
        return Some(input.text.to_string());
    };
    let mut reader = Reader { input, at: first };
    let mut imports = Vec::new();
    let mut behind = first;
    while reader.text() == "import" {
        imports.push(reader.import()?);
        behind = reader.at;
        while reader.is(Kind::Newline) || reader.is(Kind::Space) {
            reader.at += 1;
        }
    }
    if next_import(behind).is_some() {
        return None;
    }
    imports.sort_by_cached_key(|import| import.key(is_aosp));
    imports.dedup_by_key(|import| import.key(is_aosp));
    let is_indented = first > 0 && input.toks[first - 1].kind == Kind::Space;
    let prefix = &input.text[..input.toks[first - usize::from(is_indented)].start];
    let rest_start = input.toks.get(behind).map_or(input.text.len(), |tok| tok.start);
    Some(joined(
        prefix,
        &imports,
        &input.text[rest_start..],
        newlines::guess_separator(input.text),
        is_aosp,
    ))
}

fn joined(prefix: &str, imports: &[Import], rest: &str, separator: &str, is_aosp: bool) -> String {
    let mut text = prefix.to_string();
    if !prefix.is_empty() && newlines::line_ending(prefix).is_empty() {
        text.push_str(separator);
        text.push_str(separator);
    }
    for (at, import) in imports.iter().enumerate() {
        if at > 0 && import.is_apart(&imports[at - 1], is_aosp) {
            text.push_str(separator);
        }
        let word = if import.group == Group::Static { "static " } else { "" };
        let is_bare = newlines::trim(&import.trailing).is_empty();
        let trailing = if is_bare { separator } else { &import.trailing };
        text.push_str(&format!("import {word}{};{trailing}", import.name));
    }
    let rest = rest.trim_start_matches(newlines::is_space);
    if !rest.is_empty() {
        text.push_str(separator);
        text.push_str(rest);
    }
    text
}
