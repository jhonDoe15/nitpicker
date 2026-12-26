//! Functions on text.
use super::super::super::eval::Machine;
use super::super::super::extra::backtracking_match;
use super::super::super::value::{Item, Seq};
use super::super::regexes::{replacement, translated};
use super::Call;
use regex::Regex;
use std::rc::Rc;

impl Call<'_, '_, '_> {
    pub fn on_text(&self) -> Option<Seq> {
        Some(match self.key() {
            ("string", 0 | 1) => Seq::shared(self.subject()),
            ("xs:string", 1) if self.arguments[0].is_empty() => Seq::Empty,
            ("xs:string", 1) => Seq::shared(self.text(0)),
            ("concat", _) => {
                let mut joined = String::new();
                for at in 0..self.arguments.len() {
                    joined.push_str(&self.text(at));
                }
                Seq::owned(joined)
            }
            ("string-join", 1 | 2) => {
                let atoms = self.atoms(0);
                let parts: Vec<String> = atoms.iter().map(|atom| self.machine.string_of(atom)).collect();
                Seq::owned(parts.join(&self.text(1)))
            }
            ("starts-with", 2) => Seq::flag(self.text(0).starts_with(&*self.text(1))),
            ("ends-with", 2) => Seq::flag(self.text(0).ends_with(&*self.text(1))),
            ("contains", 2) => Seq::flag(self.text(0).contains(&*self.text(1))),
            ("substring-before", 2) => self.cut(|(before, _)| before),
            ("substring-after", 2) => {
                let whole = self.text(0);
                if self.text(1).is_empty() {
                    Seq::text(&whole)
                } else {
                    self.cut(|(_, after)| after)
                }
            }
            ("substring", 2 | 3) => {
                let (whole, is_in) = (self.text(0), self.window());
                let kept = whole.chars().enumerate().filter(|(at, _)| is_in(*at));
                Seq::owned(kept.map(|(_, c)| c).collect())
            }
            ("string-length", 0 | 1) => Seq::whole(self.subject().chars().count() as i64),
            ("lower-case", 1) => Seq::owned(self.text(0).to_lowercase()),
            ("upper-case", 1) => Seq::owned(self.text(0).to_uppercase()),
            ("normalize-space", 0 | 1) => {
                let subject = self.subject();
                let words = subject.split([' ', '\t', '\n', '\r']).filter(|word| !word.is_empty());
                Seq::owned(words.collect::<Vec<_>>().join(" "))
            }
            ("translate", 3) => self.translate(),
            ("compare", 2) if self.arguments.iter().any(Seq::is_empty) => Seq::Empty,
            ("compare", 2) => Seq::whole(self.text(0).cmp(&self.text(1)) as i64),
            ("string-to-codepoints", 1) => Seq::from(self.text(0).chars().map(|c| Item::Whole(c as i64)).collect()),
            ("codepoints-to-string", 1) => {
                let atoms = self.atoms(0);
                let codes = atoms.iter().map(|atom| self.machine.number_of(atom) as u32);
                Seq::owned(codes.filter_map(char::from_u32).collect())
            }
            ("matches", 2 | 3) => Seq::flag(self.matches()),
            ("replace", 3 | 4) => {
                let built = self.pattern(3);
                let whole = self.text(0);
                match built {
                    Some(built) => {
                        let by = replacement(&self.text(2));
                        Seq::owned(built.replace_all(&whole, by.as_str()).into_owned())
                    }
                    None => Seq::shared(whole),
                }
            }
            ("tokenize", 1) => Seq::from(self.text(0).split_whitespace().map(Item::text).collect()),
            ("tokenize", 2 | 3) => {
                let whole = self.text(0);
                let built = if whole.is_empty() { None } else { self.pattern(2) };
                built.map_or(Seq::Empty, |built| {
                    Seq::from(built.split(&whole).map(Item::text).collect())
                })
            }
            ("analyze-string", 2 | 3) => {
                let whole = self.text(0);
                self.pattern(2).map_or(Seq::Empty, |built| analyzed(&whole, &built))
            }
            _ => return None,
        })
    }

    /// A side of the first argument around the second one; empty when it does not hold it.
    fn cut(&self, side: for<'s> fn((&'s str, &'s str)) -> &'s str) -> Seq {
        let (whole, cut) = (self.text(0), self.text(1));
        let sides = whole.split_once(&*cut).filter(|_| !cut.is_empty());
        Seq::text(sides.map_or("", side))
    }

    /// Replaces each character of the second argument by the one at its place in the third, or by nothing.
    fn translate(&self) -> Seq {
        let from: Vec<char> = self.text(1).chars().collect();
        let to: Vec<char> = self.text(2).chars().collect();
        let translated = |c: char| match from.iter().position(|known| *known == c) {
            Some(at) => to.get(at).copied(),
            None => Some(c),
        };
        Seq::owned(self.text(0).chars().filter_map(translated).collect())
    }

    /// The regular expression in the second argument, with the flags in the argument `flags`.
    fn pattern(&self, flags: usize) -> Option<Rc<Regex>> {
        let pattern = self.text(1);
        let built = self.machine.vetted_regex(&pattern, &self.text(flags));
        if built.is_none() {
            self.machine.unread_regex(&pattern);
        }
        built
    }

    fn matches(&self) -> bool {
        let (pattern, flags) = (self.text(1), self.text(2));
        if let Some(built) = self.machine.vetted_regex(&pattern, &flags) {
            return built.is_match(&self.text(0));
        }
        let matched = backtracking_match(&translated(&pattern, &flags), &self.text(0));
        if matched.is_none() {
            self.machine.unread_regex(&pattern);
        }
        matched.unwrap_or(false)
    }
}

/// The text as XML: the parts that match, with their groups, and the parts between them.
fn analyzed(whole: &str, built: &Regex) -> Seq {
    let between = |text: &str| Machine::xml("non-match", text, None, Vec::new());
    let mut parts = Vec::new();
    let mut at = 0;
    for found in built.captures_iter(whole) {
        let all = found.get_match();
        if all.start() > at {
            parts.push(between(&whole[at..all.start()]));
        }
        let numbered = found.iter().enumerate().skip(1);
        let groups = numbered.filter_map(|(number, group)| {
            group.map(|group| Machine::xml("group", group.as_str(), Some(number as i64), Vec::new()))
        });
        parts.push(Machine::xml("match", all.as_str(), None, groups.collect()));
        at = all.end();
    }
    if at < whole.len() {
        parts.push(between(&whole[at..]));
    }
    Seq::One(Item::Xml(Machine::xml("analyze-string-result", whole, None, parts)))
}
