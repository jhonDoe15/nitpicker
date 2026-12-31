//! What the tests of a Java file call, on their own and through the other methods of the file.
use crate::java::members::{Layout, Member, MemberInfo, Range, read_header};
use crate::java::tokens::{Kind, tokenize};
use memchr::memmem;
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

struct Method<'a> {
    name: &'a str,
    is_test: bool,
    /// The names in its body.
    names: FxHashSet<&'a str>,
}

fn annotation_name<'a>(layout: &Layout<'_, 'a>, at: usize, end: usize) -> &'a str {
    let mut name = at + 1;
    while name + 2 < end && layout.text(name + 1) == "." && layout.tokens[name + 2].kind == Kind::Identifier {
        name += 2;
    }
    if name < end { layout.text(name) } else { "" }
}

fn is_test(layout: &Layout, member: Member, info: &MemberInfo, name: &str) -> bool {
    let junit3 = name.strip_prefix("test").and_then(|rest| rest.bytes().next());
    let end = info.paren.unwrap_or(member.start);
    junit3.is_some_and(|first| first.is_ascii_uppercase() || first.is_ascii_digit() || first == b'_')
        || (member.start..end).any(|at| {
            layout.text(at) == "@"
                && matches!(
                    annotation_name(layout, at, end),
                    "Test" | "ParameterizedTest" | "RepeatedTest" | "TestFactory" | "TestTemplate" | "Property"
                )
        })
}

fn methods_of<'a>(layout: &Layout<'_, 'a>) -> Vec<Method<'a>> {
    let mut ranges = vec![Range {
        from: read_header(layout).end,
        to: layout.tokens.len(),
    }];
    let mut methods = Vec::new();
    while let Some(range) = ranges.pop() {
        for member in layout.members(range) {
            let Some(info) = layout.member(member) else { continue };
            let (Some(name), Some(body)) = (info.name, layout.body_of(member)) else {
                continue;
            };
            if info.is_type {
                ranges.push(body);
                continue;
            }
            let tokens = layout.tokens[body.from..body.to].iter();
            methods.push(Method {
                name,
                is_test: is_test(layout, member, &info, name),
                names: tokens
                    .filter(|token| token.kind == Kind::Identifier)
                    .map(|token| token.text)
                    .collect(),
            });
        }
    }
    methods
}

/// Marks the pairs that one test of the file calls together.
fn mark(pairs: &[(&str, &str)], wanted: &[usize], text: &str) -> Vec<usize> {
    let tokens = tokenize(text, false);
    let methods = methods_of(&Layout::new(&tokens, false));
    let mut helpers: FxHashMap<&str, Vec<&Method>> = FxHashMap::default();
    for method in methods.iter().filter(|method| !method.is_test) {
        helpers.entry(method.name).or_default().push(method);
    }
    let mut found = Vec::new();
    for test in methods.iter().filter(|method| method.is_test) {
        let mut reached = test.names.clone();
        let mut pending: Vec<&str> = reached.iter().copied().collect();
        while let Some(name) = pending.pop() {
            for helper in helpers.get(name).into_iter().flatten() {
                pending.extend(helper.names.iter().filter(|name| reached.insert(name)));
            }
        }
        let together = |at: &&usize| reached.contains(pairs[**at].0) && reached.contains(pairs[**at].1);
        found.extend(wanted.iter().filter(together));
    }
    found
}

/// For each pair of names, whether one of the tests calls both.
pub fn tested(pairs: &[(&str, &str)], tests: &[&str]) -> Vec<bool> {
    let names: FxHashSet<&str> = pairs.iter().flat_map(|(first, second)| [*first, *second]).collect();
    let finders: Vec<(&str, memmem::Finder)> = names.iter().map(|name| (*name, memmem::Finder::new(*name))).collect();
    let marked: Vec<usize> = tests
        .par_iter()
        .flat_map_iter(|text| {
            let present: FxHashSet<&str> = finders
                .iter()
                .filter(|(_, finder)| finder.find(text.as_bytes()).is_some())
                .map(|(name, _)| *name)
                .collect();
            let both = |at: &usize| present.contains(pairs[*at].0) && present.contains(pairs[*at].1);
            let wanted: Vec<usize> = (0..pairs.len()).filter(both).collect();
            if wanted.is_empty() {
                Vec::new()
            } else {
                mark(pairs, &wanted, text)
            }
        })
        .collect();
    let mut tested = vec![false; pairs.len()];
    for at in marked {
        tested[at] = true;
    }
    tested
}
