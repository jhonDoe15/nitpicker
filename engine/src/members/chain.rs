//! A decision written as `if`s or nested conditionals: what each condition names, and the runs that decide one value.

/// A condition that only compares one value with members.
#[derive(Clone, Debug)]
pub struct Test {
    pub subject: String,
    pub named: Vec<String>,
    pub owner: Option<String>,
}

impl Test {
    /// A check for a missing value: it names nothing and may stand among the others.
    pub fn absent(subject: String) -> Test {
        Test {
            subject,
            named: Vec::new(),
            owner: None,
        }
    }

    /// Both sides of `||`, when they compare the same value.
    pub fn or(mut self, other: Test) -> Option<Test> {
        let same = self.subject == other.subject;
        let agree = self.owner.is_none() || other.owner.is_none() || self.owner == other.owner;
        self.owner = self.owner.or(other.owner);
        self.named.extend(other.named);
        (same && agree).then_some(self)
    }
}

/// The one test that a list of conditions over the same value adds up to.
pub fn joined(tests: impl IntoIterator<Item = Option<Test>>) -> Option<Test> {
    let mut tests = tests.into_iter();
    let first = tests.next()??;
    tests.try_fold(first, |all, next| all.or(next?))
}

/// One `if` of a statement list.
pub struct Arm {
    /// What it decides, when every condition of its `else if`s compares the same value.
    pub test: Option<Test>,
    /// It has no `else` and every branch leaves.
    pub leaves: bool,
    /// The conditions as written.
    pub conditions: String,
}

/// The stretches of consecutive leaving `if`s over one value: the first and the index after the last, with their test.
/// A stretch is left out when another `if` beside it also looks at the value.
pub fn runs(statements: &[Option<Arm>]) -> Vec<(usize, usize, Test)> {
    let leaving = |at: usize| statements.get(at)?.as_ref().filter(|arm| arm.leaves)?.test.clone();
    let mut found = Vec::new();
    let mut at = 0;
    while at < statements.len() {
        let Some(mut test) = leaving(at) else {
            at += 1;
            continue;
        };
        let mut end = at + 1;
        while let Some(next) = leaving(end).filter(|next| next.subject == test.subject) {
            let Some(both) = test.clone().or(next) else { break };
            test = both;
            end += 1;
        }
        let looks = |(index, arm): (usize, &Option<Arm>)| {
            !(at..end).contains(&index)
                && arm
                    .as_ref()
                    .is_some_and(|arm| super::model::mentions(&arm.conditions, &test.subject))
        };
        if !test.named.is_empty() && !statements.iter().enumerate().any(looks) {
            found.push((at, end, test));
        }
        at = end;
    }
    found
}
