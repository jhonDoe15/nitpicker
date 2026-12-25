//! is-immutable-type 5.0.4 `getTypeImmutabilityHelper` (BSD-3-Clause): the task stack that rates a type Mutable,
//! ReadonlyShallow, ReadonlyDeep or Immutable. Tasks live in one list and refer to each other by index, as the JS
//! tasks share objects; every step, the order tasks are pushed in and the value the next check reads from the
//! last finished task follow the original, because the cached partial values depend on them.
use super::shapes::{self, Data};
use super::{CALCULATING, Walker};

#[derive(Clone, Copy, PartialEq)]
pub enum Stage {
    Triage,
    Reduce,
    Properties,
    Reference,
    Index,
    CheckDone,
    Done,
}

/// What a check that finds the type not yet rated does next.
#[derive(Clone, Copy)]
pub enum Next {
    /// After the properties: the type arguments of a reference, else the index signatures.
    AfterProperties,
    /// After the type arguments: the index signatures.
    AfterArguments,
    /// The last check: the value between the limits.
    Settle,
    /// After the string index signatures: the number ones.
    NumberIndexes,
    /// For arrays: the type arguments.
    ArrayArguments,
}

pub struct Task {
    pub data: Option<Data>,
    pub stage: Stage,
    pub immutability: f64,
    pub limits: (f64, f64),
    pub children: Vec<usize>,
    pub keeps_max: bool,
    pub of: usize,
    pub next: Option<Next>,
    /// For a check: how many tasks had finished when it was made.
    pub seen: u64,
}

impl Task {
    fn new(data: Data) -> Task {
        Task {
            data: Some(data),
            stage: Stage::Triage,
            immutability: CALCULATING,
            limits: (0.0, 0.0),
            children: Vec::new(),
            keeps_max: false,
            of: 0,
            next: None,
            seen: 0,
        }
    }
}

/// `min`: the lower of two values, an unknown value ignored.
pub fn least(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        return b;
    }
    if b.is_nan() {
        return a;
    }
    a.min(b)
}

/// `max`: the higher of two values, an unknown value ignored.
pub fn most(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        return b;
    }
    if b.is_nan() {
        return a;
    }
    a.max(b)
}

impl Walker<'_> {
    pub fn add(&mut self, task: Task) -> usize {
        self.tasks.push(task);
        self.tasks.len() - 1
    }

    pub fn task(&mut self, data: Data) -> usize {
        self.add(Task::new(data))
    }

    /// A task that reduces the values of `children` once they are known, kept under the parent's type.
    pub fn reducer(&mut self, parent: usize, children: Vec<usize>, keeps_max: bool) -> usize {
        let data = self.tasks[parent].data.clone();
        self.add(Task {
            data,
            stage: Stage::Reduce,
            children,
            keeps_max,
            ..Task::new_blank()
        })
    }

    /// A task that checks whether the task before it rated `of`, else does `next`.
    pub fn check(&mut self, of: usize, next: Next) -> usize {
        let seen = self.finished;
        self.add(Task {
            stage: Stage::CheckDone,
            of,
            next: Some(next),
            seen,
            ..Task::new_blank()
        })
    }

    /// A finished value standing in a reducer's children.
    pub fn known(&mut self, immutability: f64) -> usize {
        self.add(Task {
            stage: Stage::Done,
            immutability,
            ..Task::new_blank()
        })
    }

    pub fn rate(&mut self, data: Data) -> f64 {
        let first = self.task(data);
        self.stack = vec![first];
        let mut previous = f64::NAN;
        let mut state = first;
        while let Some(popped) = self.stack.pop() {
            state = popped;
            match self.tasks[popped].stage {
                Stage::Triage => self.triage(popped),
                Stage::Reduce => self.reduce(popped),
                Stage::Reference => self.reference(popped),
                Stage::Index => shapes::index_signatures(self, popped),
                Stage::CheckDone => {
                    self.check_done(popped, previous);
                    state = self.tasks[popped].of;
                }
                Stage::Properties | Stage::Done => {}
            }
            if self.types.refused.is_some() {
                return f64::NAN;
            }
            let immutability = self.tasks[state].immutability;
            if immutability != CALCULATING {
                if let Some(data) = self.tasks[state].data.clone() {
                    self.keep(&data, immutability);
                }
                previous = immutability;
                self.finished += 1;
            }
        }
        let result = self.tasks[state].immutability;
        if result == CALCULATING {
            super::IMMUTABLE
        } else {
            result
        }
    }

    fn triage(&mut self, state: usize) {
        let Some(data) = self.tasks[state].data.clone() else {
            return;
        };
        if let Some(cached) = self.cached(&data) {
            self.tasks[state].immutability = cached;
            return;
        }
        if self.is_overridden(&data) {
            self.tasks[state].immutability = super::MUTABLE;
            self.keep(&data, super::MUTABLE);
            return;
        }
        self.keep(&data, CALCULATING);
        shapes::triage(self, state, &data);
    }

    fn reference(&mut self, state: usize) {
        let check = self.check(state, Next::AfterArguments);
        self.stack.push(check);
        shapes::type_arguments(self, state);
    }

    fn reduce(&mut self, state: usize) {
        let children = std::mem::take(&mut self.tasks[state].children);
        let mut value = self.tasks[children[0]].immutability;
        for child in &children[1..] {
            let next = self.tasks[*child].immutability;
            value = if self.tasks[state].keeps_max {
                most(value, next)
            } else {
                least(value, next)
            };
        }
        self.tasks[state].children = children;
        self.tasks[state].immutability = value;
    }

    /// `taskCheckDone`. The original lowers the upper limit by the value the last finished task left, also when
    /// the type it checks walked nothing of its own: then that value belongs to an unrelated type walked before,
    /// often a sibling in a union whose order follows type ids, and an object with only readonly index signatures
    /// could come out Mutable. Such a value is not read here; see the known differences of the rule.
    fn check_done(&mut self, check: usize, previous: f64) {
        let of = self.tasks[check].of;
        let own = self.finished != self.tasks[check].seen;
        if own && previous != CALCULATING {
            let (low, high) = self.tasks[of].limits;
            let high = least(high, previous);
            self.tasks[of].limits.1 = high;
            if low >= high {
                self.tasks[of].immutability = low;
                return;
            }
        }
        let Some(next) = self.tasks[check].next else { return };
        match next {
            Next::AfterProperties => {
                let stage = if shapes::has_type_arguments(self, of) {
                    Stage::Reference
                } else {
                    Stage::Index
                };
                self.tasks[of].stage = stage;
                self.stack.push(of);
            }
            Next::AfterArguments => {
                self.tasks[of].stage = Stage::Index;
                self.stack.push(of);
            }
            Next::Settle => {
                let (low, high) = self.tasks[of].limits;
                self.tasks[of].stage = Stage::Done;
                self.tasks[of].immutability = most(low, high);
                self.stack.push(of);
            }
            Next::NumberIndexes => shapes::number_index_signatures(self, of),
            Next::ArrayArguments => {
                if shapes::has_type_arguments(self, of) {
                    shapes::type_arguments(self, of);
                }
            }
        }
    }
}

impl Task {
    fn new_blank() -> Task {
        Task {
            data: None,
            stage: Stage::Done,
            immutability: CALCULATING,
            limits: (0.0, 0.0),
            children: Vec::new(),
            keeps_max: false,
            of: 0,
            next: None,
            seen: 0,
        }
    }
}
