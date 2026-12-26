use crate::engine::finding::Finding;
use std::collections::BTreeMap;

pub const RULE: &str = "repeated-condition";

const EXAMPLES: usize = 3;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Atom {
    pub negated: bool,
    pub member: String,
    pub constant: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Reach {
    Everywhere,
    Area,
    Within(String),
    Nowhere,
}

#[derive(Clone)]
pub struct Home {
    pub method: String,
    pub negated: bool,
    pub reach: Reach,
}

pub struct Site {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub written: String,
    pub negated: bool,
    pub home: Option<Home>,
    pub area: String,
}

pub type Key = (String, Vec<Atom>);

pub fn decided(mut atoms: Vec<Atom>, negated: bool) -> Option<Vec<Atom>> {
    if negated {
        for atom in &mut atoms {
            atom.negated = !atom.negated;
        }
    }
    atoms.sort();
    atoms.dedup();
    let mut members: Vec<&str> = atoms.iter().map(|atom| atom.member.as_str()).collect();
    members.sort_unstable();
    members.dedup();
    (members.len() >= 2).then_some(atoms)
}

fn within(area: &str, outer: &str) -> bool {
    area.strip_prefix(outer)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
}

fn advice(site: &Site, name: &str, homes: &[(&Site, &Home)]) -> String {
    let reached = homes.iter().find(|(held, home)| match &home.reach {
        Reach::Everywhere => true,
        Reach::Area => held.area == site.area,
        Reach::Within(area) => within(&site.area, area),
        Reach::Nowhere => false,
    });
    match reached {
        Some((held, home)) if home.negated == site.negated => {
            format!("`{}()` in {} already decides it; call that", home.method, held.file)
        }
        Some((held, home)) => {
            format!(
                "`{}()` in {} decides the opposite; call it with `!`",
                home.method, held.file
            )
        }
        None => match homes.first() {
            Some((held, home)) => format!(
                "`{}()` in {} answers it but cannot be called from here; make it reachable and call it",
                home.method, held.file
            ),
            None => format!("Give `{name}` one method that answers it and call that"),
        },
    }
}

fn one_file(held: &[Site]) -> bool {
    held.windows(2).all(|pair| pair[0].file == pair[1].file)
}

fn last_parts(name: &str, count: usize) -> String {
    let parts: Vec<&str> = name.split(['.', '$', ':']).filter(|part| !part.is_empty()).collect();
    parts[parts.len().saturating_sub(count)..].join(".")
}

/// What a condition decides, however it is written: neither the receiver, the order, the layout nor the place of the
/// type is part of it.
fn decision(name: &str, atoms: &[Atom]) -> String {
    let parts: Vec<String> = atoms
        .iter()
        .map(|atom| {
            let sign = if atom.negated { "!" } else { "" };
            let constant = atom.constant.as_ref().map(|held| format!("={}", last_parts(held, 2)));
            format!("{sign}{}{}", atom.member, constant.unwrap_or_default())
        })
        .collect();
    format!("{name} {}", parts.join("|"))
}

pub fn findings(sites: BTreeMap<Key, Vec<Site>>, named: impl Fn(&str) -> String) -> Vec<Finding> {
    let mut found = Vec::new();
    for ((subject, atoms), mut held) in sites {
        held.sort_by(|a, b| (&a.file, a.line, a.column).cmp(&(&b.file, b.line, b.column)));
        if one_file(&held) {
            continue;
        }
        let name = named(&subject);
        let decision = decision(&name, &atoms);
        let homes: Vec<(&Site, &Home)> = held
            .iter()
            .filter_map(|site| site.home.as_ref().map(|home| (site, home)))
            .collect();
        for site in held.iter().filter(|site| site.home.is_none()) {
            let others: Vec<String> = held
                .iter()
                .filter(|other| other.file != site.file)
                .take(EXAMPLES)
                .map(|other| format!("{}:{}", other.file, other.line))
                .collect();
            let message = format!(
                "`{}` decides the same thing about `{name}` as the condition at {}. {}, so a change reaches every \
                 copy.",
                site.written,
                others.join(", "),
                advice(site, &name, &homes)
            );
            found.push(Finding {
                file: site.file.clone(),
                line: site.line,
                column: site.column,
                rule: RULE.to_string(),
                message,
                symbol: Some(decision.clone()),
                priority: None,
                arguments: None,
                end: None,
            });
        }
    }
    found.sort();
    found
}

pub fn written(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn place(text: &str, node: tree_sitter::Node) -> (usize, usize) {
    let start = node.start_position();
    let line_start = node.start_byte() - start.column;
    (start.row + 1, text[line_start..node.start_byte()].chars().count() + 1)
}
