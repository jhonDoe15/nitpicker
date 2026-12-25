//! `classes/Lines.java`: the source line of each node of a method. For Kotlin the class file's line numbers go
//! through the SMAP of the `SourceDebugExtension` attribute, so that inlined code reports the line of its call.
use crate::java::bytecode::class::{ClassFile, Method};
use crate::java::bytecode::code::Node;
use std::collections::HashMap;

/// A class file's line numbers are 16 bits wide: output lines above this are never asked for.
const LAST_LINE: i64 = 65_535;

#[derive(Debug, Default)]
pub struct Lines {
    call_sites: HashMap<i64, i32>,
    own: HashMap<i64, i32>,
    mapped: bool,
    home: i32,
    file: Option<String>,
}

/// Java's `String.trim`.
fn trim(text: &str) -> &str {
    text.trim_matches(|letter: char| letter <= ' ')
}

fn digits(text: &str) -> Option<(i32, &str)> {
    let end = text.find(|letter: char| !letter.is_ascii_digit()).unwrap_or(text.len());
    Some((text[..end].parse().ok()?, &text[end..]))
}

/// A number after `mark`, when the text starts with `mark`.
fn after<'a>(text: &'a str, mark: char) -> Option<(Option<i32>, &'a str)> {
    match text.strip_prefix(mark) {
        Some(rest) => digits(rest).map(|(number, rest)| (Some(number), rest)),
        None => Some((None, text)),
    }
}

/// One row of a `*L` section: `input[#file][,repeat]:output[,increment]`.
fn entry(line: &str) -> Option<[i32; 5]> {
    let (input, rest) = digits(line)?;
    let (file, rest) = after(rest, '#')?;
    let (repeat, rest) = after(rest, ',')?;
    let (output, rest) = digits(rest.strip_prefix(':')?)?;
    let (increment, rest) = after(rest, ',')?;
    rest.is_empty().then_some([
        input,
        file.unwrap_or(1),
        repeat.unwrap_or(1),
        output,
        increment.unwrap_or(1),
    ])
}

impl Lines {
    /// `Lines.of(ClassNode)`.
    pub fn of(class: &ClassFile) -> Lines {
        let name: &str = &class.name;
        let from = name.rfind('/').map_or(0, |slash| slash + 1);
        let top = name[from..].find('$').map_or(name, |dollar| &name[..from + dollar]);
        let mut lines = Lines {
            home: 1,
            ..Lines::default()
        };
        let Some(smap) = class.source_debug.as_deref().filter(|smap| smap.starts_with("SMAP")) else {
            return lines;
        };
        lines.mapped = true;
        let rows: Vec<&str> = smap.split('\n').collect();
        let (mut stratum, mut section) = ("", "");
        for (row, raw) in rows.iter().enumerate() {
            let line = trim(raw);
            if let Some(name) = line.strip_prefix("*S ") {
                (stratum, section) = (trim(name), "");
            } else if line.starts_with('*') {
                section = line;
            } else if section == "*F"
                && stratum == "Kotlin"
                && line.starts_with("+ ")
                && rows.get(row + 1).is_some_and(|next| trim(next) == top)
            {
                lines.home_file(trim(&line[2..]));
            } else if section == "*L" {
                lines.read(line, stratum == "KotlinDebug");
            }
        }
        lines
    }

    fn home_file(&mut self, text: &str) {
        let (number, path) = match text.split_once(' ') {
            Some((number, path)) => (number, Some(path)),
            None => (text, None),
        };
        let Ok(home) = number.parse() else { return };
        self.home = home;
        self.file = path.filter(|_| home != 1).map(String::from);
    }

    fn read(&mut self, line: &str, debug: bool) {
        let Some([input, file, repeat, output, increment]) = entry(line) else {
            return;
        };
        if !debug && file != self.home {
            return;
        }
        let target = if debug { &mut self.call_sites } else { &mut self.own };
        for step in 0..i64::from(repeat) {
            let first = i64::from(output) + step * i64::from(increment);
            if first > LAST_LINE {
                break;
            }
            for offset in 0..i64::from(increment.max(1)) {
                if first + offset > LAST_LINE {
                    break;
                }
                let source = if debug { input } else { input.wrapping_add(step as i32) };
                target.entry(first + offset).or_insert(source);
            }
        }
    }

    /// The file the class's own lines belong to, when the SMAP names one other than the first.
    pub fn file(&self) -> Option<&str> {
        self.file.as_deref()
    }

    /// `Lines.source`: the source line of a class-file line, -1 when the SMAP has none.
    pub fn source(&self, raw: i32) -> i32 {
        if !self.mapped {
            return raw;
        }
        let key = i64::from(raw);
        self.call_sites
            .get(&key)
            .or_else(|| self.own.get(&key))
            .copied()
            .unwrap_or(-1)
    }

    /// `Lines.of(MethodNode)`: the line of every node.
    pub fn of_method(&self, method: &Method) -> Vec<i32> {
        let mut current = 0;
        let nodes = method.code.as_ref().map_or(&[][..], |code| &code.nodes);
        let line = |node: &Node| {
            if let Node::Line { line, .. } = node {
                let found = self.source(i32::from(*line));
                current = if found < 0 { current } else { found };
            }
            current
        };
        nodes.iter().map(line).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kotlin(name: &str, smap: &str) -> Lines {
        Lines::of(&ClassFile {
            name: name.into(),
            source_debug: Some(smap.to_string()),
            ..ClassFile::default()
        })
    }

    #[test]
    fn reads_entries_like_the_pattern() {
        assert_eq!(entry("1#2,3:40,5"), Some([1, 2, 3, 40, 5]));
        assert_eq!(entry("7:9"), Some([7, 1, 1, 9, 1]));
        assert_eq!(entry("7:9 "), None);
        assert_eq!(entry("7#:9"), None);
        assert_eq!(entry("x:9"), None);
    }

    #[test]
    fn inlined_lines_report_the_call_site() {
        let smap = "SMAP\nA.kt\nKotlin\n*S Kotlin\n*F\n+ 1 A.kt\np/A\n+ 2 B.kt\np/BKt\n*L\n1#1,20:1\n5#2,3:21\n\
                    *E\n*S KotlinDebug\n*F\n+ 1 A.kt\np/A\n*L\n9#1:21,3\n*E\n";
        let lines = kotlin("p/A$inner", smap);
        assert_eq!(
            (lines.source(4), lines.source(21), lines.source(23), lines.source(24)),
            (4, 9, 9, -1)
        );
        assert_eq!(lines.file(), None);
    }

    #[test]
    fn a_class_whose_file_is_not_the_first_names_it() {
        let smap = "SMAP\nB.kt\nKotlin\n*S Kotlin\n*F\n+ 1 A.kt\np/AKt\n+ 2 B.kt\np/B\n*L\n3#2,2:10\n4#1:30\n*E\n";
        let lines = kotlin("p/B", smap);
        assert_eq!(
            (lines.file(), lines.source(11), lines.source(30)),
            (Some("B.kt"), 4, -1)
        );
    }

    #[test]
    fn a_class_without_a_map_keeps_its_lines() {
        assert_eq!(Lines::of(&ClassFile::default()).source(12), 12);
    }
}
