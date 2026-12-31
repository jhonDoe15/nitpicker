use crate::typescript::value_flow::Place;
use std::collections::BTreeSet;

/// What a claim is trusted with, the one to name first last.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    Readable,
    User,
    Records,
    Token,
    LetsIn,
}

#[derive(Clone, Debug)]
pub struct Trust {
    pub kind: Kind,
    pub claim: Option<String>,
}

#[derive(Clone)]
pub struct Candidate {
    pub place: Place,
    /// The call as it is written, or nothing for a token that is parsed by hand.
    pub call: Option<String>,
    pub check: &'static str,
    pub tokens: Vec<String>,
    /// Verified before it was decoded.
    pub checked: bool,
    pub superseded: bool,
    /// Read from the part that is the header where a token has three of them.
    pub header: bool,
    pub trusts: Vec<Trust>,
}

#[derive(Default, Clone)]
pub struct Verified {
    pub tokens: BTreeSet<String>,
    /// A middleware that verifies whatever token the request has.
    pub all: bool,
}

impl Verified {
    pub fn covers(&self, tokens: &[String]) -> bool {
        self.all || tokens.iter().any(|token| self.tokens.contains(token))
    }

    fn both(&self, other: &Verified) -> Verified {
        Verified {
            tokens: self.tokens.intersection(&other.tokens).cloned().collect(),
            all: self.all && other.all,
        }
    }
}

pub struct Branch {
    base: Verified,
    ends: Vec<Verified>,
    /// The first arm runs on the machine of a developer only.
    development: bool,
    /// The arm that runs answers the caller, so nothing goes on from it.
    refuses: bool,
    arms: usize,
    /// How many tokens were decoded before the arm that runs.
    first: usize,
}

#[derive(Default)]
pub struct Judge {
    pub candidates: Vec<Candidate>,
    pub verified: Verified,
    branches: Vec<Branch>,
    next_is_development: bool,
}

impl Judge {
    pub fn on_development_only(&self) -> bool {
        self.branches.iter().any(|one| one.development && one.arms == 0)
    }

    pub fn expect_development(&mut self, expected: bool) {
        self.next_is_development = expected;
    }

    pub fn open_branch(&mut self) {
        self.branches.push(Branch {
            base: self.verified.clone(),
            ends: Vec::new(),
            development: std::mem::take(&mut self.next_is_development),
            refuses: false,
            arms: 0,
            first: self.candidates.len(),
        });
    }

    pub fn close_arm(&mut self, exits: bool) {
        let Some(branch) = self.branches.last_mut() else {
            return;
        };
        branch.arms += 1;
        for decoded in self.candidates.iter_mut().skip(branch.first) {
            decoded.checked |= self.verified.covers(&decoded.tokens);
        }
        branch.first = self.candidates.len();
        let refuses = std::mem::take(&mut branch.refuses);
        if !(exits || refuses) {
            branch.ends.push(self.verified.clone());
        }
        self.verified = branch.base.clone();
    }

    /// The handler of a failed check of an expired token runs after the signature was found good.
    pub fn keep_first_arm(&mut self) {
        if let Some(found) = self.branches.last().and_then(|branch| branch.ends.first()) {
            self.verified = found.clone();
        }
    }

    pub fn refuses(&mut self) {
        if let Some(branch) = self.branches.last_mut() {
            branch.refuses = true;
        }
    }

    pub fn merge_branch(&mut self) {
        let Some(branch) = self.branches.pop() else {
            return;
        };
        let ends = branch.ends.into_iter();
        self.verified = ends.reduce(|one, other| one.both(&other)).unwrap_or(branch.base);
    }

    pub fn verify(&mut self, tokens: impl IntoIterator<Item = String>) {
        self.verified.tokens.extend(tokens);
    }

    /// What a token says goes out with the token itself, so whoever receives it can check the two.
    pub fn sent_along(&mut self, id: usize, given: &[String]) {
        if let Some(candidate) = self.candidates.get_mut(id) {
            candidate.checked |= candidate.tokens.iter().any(|token| given.contains(token));
        }
    }

    pub fn trust(&mut self, id: usize, kind: Kind, claim: Option<String>) {
        if let Some(candidate) = self.candidates.get_mut(id) {
            candidate.trusts.push(Trust { kind, claim });
        }
    }

    pub fn start(&mut self) {
        self.verified = Verified::default();
        self.branches.clear();
        self.candidates.clear();
    }
}
