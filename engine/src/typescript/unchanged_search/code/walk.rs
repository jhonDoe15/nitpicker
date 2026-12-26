//! Moving through the nodes of a module.
use super::{Function, FunctionId, Id, Key, Kind, Module, Symbol, Turns};

fn given(kind: &Kind) -> Vec<Id> {
    match kind {
        Kind::List(all) | Kind::Template(all) | Kind::Sequence(all) | Kind::Targets(all) | Kind::Unread(all) => {
            all.clone()
        }
        Kind::Declare { init, defaults } => init.iter().chain(defaults).copied().collect(),
        Kind::Return(value) | Kind::Yield(value) => value.iter().copied().collect(),
        Kind::Throw(value)
        | Kind::Not(value)
        | Kind::Unary(value)
        | Kind::Step(value)
        | Kind::Delete(value)
        | Kind::Await(value) => vec![*value],
        Kind::If { test, yes, no } => [*test, *yes].into_iter().chain(*no).collect(),
        Kind::Choice { test, yes, no } => vec![*test, *yes, *no],
        Kind::Switch { on, cases } => {
            let cases = cases
                .iter()
                .flat_map(|(test, body)| test.iter().copied().chain([*body]));
            [*on].into_iter().chain(cases).collect()
        }
        Kind::Try { body, catch, last } => [*body].into_iter().chain(*catch).chain(*last).collect(),
        Kind::Labeled { body, .. } => vec![*body],
        Kind::Member { object, .. } => vec![*object],
        Kind::Index { object, key } => vec![*object, *key],
        Kind::Call { callee, given, .. } => [*callee]
            .into_iter()
            .chain(given.iter().map(|item| item.value))
            .collect(),
        Kind::Binary { left, right, .. } | Kind::Logic { left, right, .. } => vec![*left, *right],
        Kind::Assign { target, value, .. } => vec![*target, *value],
        _ => Vec::new(),
    }
}

impl Module {
    pub fn children(&self, id: Id) -> Vec<Id> {
        match &self.nodes[id].kind {
            Kind::Loop { turns, body } => {
                let mut found = match turns {
                    Turns::Of { list, .. } => vec![*list],
                    Turns::In { object } => vec![*object],
                    Turns::Test { start, test, step } => start.iter().chain(test).chain(step).copied().collect(),
                };
                found.push(*body);
                found
            }
            Kind::Object(entries) => {
                let mut found = Vec::new();
                for (key, value) in entries {
                    if let Key::Computed(key) = key {
                        found.push(*key);
                    }
                    found.push(*value);
                }
                found
            }
            Kind::Array(items) => items.iter().map(|item| item.value).collect(),
            Kind::Element {
                attributes, children, ..
            } => attributes
                .iter()
                .map(|(_, value)| *value)
                .chain(children.iter().copied())
                .collect(),
            Kind::Function(function) => {
                let function = &self.functions[*function];
                let parameters = function.parameters.iter().filter_map(|one| one.default);
                parameters
                    .chain(function.defaults.iter().copied())
                    .chain([function.body])
                    .collect()
            }
            Kind::Class(class) => {
                let class = &self.classes[*class];
                let methods = class
                    .methods
                    .iter()
                    .map(|(_, function)| *function)
                    .chain(class.constructor);
                let methods = methods.map(|function| self.functions[function].node);
                class
                    .fields
                    .iter()
                    .filter_map(|field| field.value)
                    .chain(methods)
                    .collect()
            }
            other => given(other),
        }
    }

    pub fn kind(&self, id: Id) -> &Kind {
        &self.nodes[id].kind
    }

    pub fn parent(&self, id: Id) -> Id {
        self.nodes[id].parent
    }

    /// Whether `inner` is written inside `outer`, or is it.
    pub fn holds(&self, outer: Id, inner: Id) -> bool {
        self.nodes[outer].start <= self.nodes[inner].start && self.nodes[inner].end <= self.nodes[outer].end
    }

    /// The nodes around a node, from the inside out.
    pub fn above(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        let mut at = id;
        std::iter::from_fn(move || {
            let next = self.nodes[at].parent;
            (next != at).then(|| {
                at = next;
                next
            })
        })
    }

    pub fn holder(&self, id: Id) -> Option<FunctionId> {
        self.above(id).find_map(|above| match self.kind(above) {
            Kind::Function(function) => Some(*function),
            _ => None,
        })
    }

    /// Whether a variable is declared inside a piece of code.
    pub fn declares(&self, region: Id, symbol: Symbol) -> bool {
        let (node, start) = (&self.nodes[region], self.symbols[symbol].start);
        node.start <= start && start < node.end
    }

    pub fn function(&self, id: FunctionId) -> &Function {
        &self.functions[id]
    }

    /// Every node of a piece of code, functions made in it included.
    pub fn within(&self, region: Id) -> Vec<Id> {
        let mut found = Vec::new();
        let mut left = vec![region];
        while let Some(id) = left.pop() {
            found.push(id);
            left.extend(self.children(id).into_iter().rev());
        }
        found
    }

    /// Like `within`, without the insides of functions other than the region itself.
    pub fn run_in(&self, region: Id) -> Vec<Id> {
        let mut found = Vec::new();
        let mut left = vec![region];
        while let Some(id) = left.pop() {
            found.push(id);
            if id == region || !matches!(self.kind(id), Kind::Function(_) | Kind::Class(_)) {
                left.extend(self.children(id).into_iter().rev());
            }
        }
        found
    }

    /// The values a function gives back.
    pub fn answers(&self, function: FunctionId) -> Vec<Id> {
        let function = self.function(function);
        if function.is_expression {
            return vec![function.body];
        }
        let given = self
            .run_in(function.body)
            .into_iter()
            .filter_map(|id| match self.kind(id) {
                Kind::Return(value) => *value,
                _ => None,
            });
        given.collect()
    }

    /// The variable that a chain of members starts at: `graph` in `graph.edges[0].to`.
    pub fn base(&self, id: Id) -> Option<Symbol> {
        match self.kind(id) {
            Kind::Name(symbol) => Some(*symbol),
            Kind::Member { object, .. } | Kind::Index { object, .. } => self.base(*object),
            Kind::Call { callee, .. } => match self.kind(*callee) {
                Kind::Member { object, .. } => self.base(*object),
                _ => None,
            },
            _ => None,
        }
    }
}

impl super::Source {
    /// The value that a variable is set to, or is taken out of.
    pub fn value(&self) -> Option<Id> {
        match self.from {
            super::From::Value(id) | super::From::Element(id) => Some(id),
            _ => None,
        }
    }
}
