//! The files each rule runs on. Rules of one ruleset share their path patterns, so each distinct pattern is
//! compiled once, and matched at most once per file.
use super::Written;
use std::collections::HashMap;

struct Patterns {
    include: Vec<usize>,
    exclude: Vec<usize>,
}

#[derive(Default)]
pub struct Scopes {
    distinct: Vec<regex::Regex>,
    numbers: HashMap<String, usize>,
    rules: Vec<Patterns>,
}

impl Scopes {
    /// Adds the scope of the next rule. A rule with a pattern that cannot be read gets no scope.
    pub fn add(&mut self, rule: &Written) -> Result<(), regex::Error> {
        let include = self.numbered(&rule.include)?;
        let exclude = self.numbered(&rule.exclude)?;
        self.rules.push(Patterns { include, exclude });
        Ok(())
    }

    /// Adds a scope that covers every path, for a rule whose patterns cannot be read: PMD applies its own
    /// patterns to the rule it is handed back, so covering more files than needed is safe.
    pub fn add_everywhere(&mut self) {
        self.rules.push(Patterns {
            include: Vec::new(),
            exclude: Vec::new(),
        });
    }

    fn numbered(&mut self, patterns: &[String]) -> Result<Vec<usize>, regex::Error> {
        patterns.iter().map(|pattern| self.number(pattern)).collect()
    }

    fn number(&mut self, pattern: &str) -> Result<usize, regex::Error> {
        if let Some(number) = self.numbers.get(pattern) {
            return Ok(*number);
        }
        self.distinct.push(regex::Regex::new(&format!("^(?:{pattern})$"))?);
        self.numbers.insert(pattern.to_string(), self.distinct.len() - 1);
        Ok(self.distinct.len() - 1)
    }

    /// Per rule, in the order added: whether it runs on the file at `path`.
    pub fn covering(&self, path: &str) -> Vec<bool> {
        let mut answers = vec![None; self.distinct.len()];
        let mut matches =
            |number: &usize| *answers[*number].get_or_insert_with(|| self.distinct[*number].is_match(path));
        self.rules
            .iter()
            .map(|rule| !rule.exclude.iter().any(&mut matches) || rule.include.iter().any(&mut matches))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Scopes;
    use crate::java::pmd::rules::Written;

    fn rule(include: &[&str], exclude: &[&str]) -> Written {
        serde_json::from_value(serde_json::json!({"name": "R", "include": include, "exclude": exclude})).expect("rule")
    }

    #[test]
    fn answers_each_rule_and_compiles_each_pattern_once() {
        let mut scopes = Scopes::default();
        scopes.add(&rule(&[], &[".*Test\\.java"])).expect("exclude");
        scopes
            .add(&rule(&[".*/KeptTest\\.java"], &[".*Test\\.java"]))
            .expect("include");
        scopes.add(&rule(&[], &[])).expect("no pattern");
        assert!(scopes.add(&rule(&["("], &[])).is_err());
        scopes.add_everywhere();
        assert_eq!(scopes.distinct.len(), 2);
        assert_eq!(scopes.covering("a/Main.java"), [true, true, true, true]);
        assert_eq!(scopes.covering("a/OtherTest.java"), [false, false, true, true]);
        assert_eq!(scopes.covering("a/KeptTest.java"), [false, true, true, true]);
    }
}
