//! `state/flow/Aliases.java`: the objects and the request data that field reads, field writes and calls hand on.
use super::{ARG, FIELD, Flow, HELD, Id, Ids, LAMBDA, NEW, OUTER, SELF, SINGLETON, STATIC, id};

/// The class that declares a field or method, and which classes hold state.
pub struct Holder<'a> {
    pub owner: &'a str,
    pub stateful: &'a dyn Fn(&str) -> bool,
}

impl Holder<'_> {
    /// `Aliases.fieldOf`: what a field read or write through a value with these aliases reaches.
    pub fn field_of(&self, alias: &Ids, name: &str) -> Ids {
        let owner = self.owner;
        let mut fields = Ids::new();
        let own = alias.contains(SELF);
        if own {
            fields.insert(id(format!("{FIELD}{name}")));
        }
        for found in alias {
            if let Some(outer) = found.strip_prefix(OUTER) {
                fields.insert(id(format!("{HELD}{outer}#{name}")));
            } else if !own && !found.starts_with(NEW) && !found.starts_with(LAMBDA) && (self.stateful)(owner) {
                fields.insert(id(format!("{HELD}{owner}#{name}")));
            } else if let Some(field) = found.strip_prefix(STATIC).filter(|_| !own) {
                fields.insert(id(format!("{SINGLETON}{field}")));
            } else if !own {
                fields.insert(found.clone());
            }
        }
        fields
    }

    /// `Aliases.held`: what a call returns, from what its callee returns.
    pub fn held(&self, returns: &Ids, values: &[Flow], instance: bool) -> Ids {
        let mut held = Ids::new();
        for found in returns {
            if [STATIC, HELD, SINGLETON].iter().any(|prefix| found.starts_with(prefix)) {
                held.insert(found.clone());
            } else if let Some(index) = found.strip_prefix(ARG) {
                let value = index.parse::<usize>().ok().and_then(|index| values.get(index));
                held.extend(value.into_iter().flat_map(Flow::alias).cloned());
            } else if let Some(field) = found.strip_prefix(FIELD).filter(|_| instance && !values.is_empty()) {
                held.extend(self.field_of(values[0].alias(), field));
            }
        }
        held
    }
}

pub fn returnable(found: &str) -> bool {
    [STATIC, FIELD, HELD, SINGLETON, ARG]
        .iter()
        .any(|prefix| found.starts_with(prefix))
}

pub fn taint_of(values: &[Flow], from: usize) -> Ids {
    values
        .iter()
        .skip(from)
        .flat_map(|value| value.taint().iter().cloned())
        .collect()
}

/// `Aliases.dataOf`: the taint of the values that are no lambdas.
pub fn data_of(values: &[Flow]) -> Ids {
    let data = values
        .iter()
        .filter(|value| !value.alias().iter().any(|found| found.starts_with(LAMBDA)));
    data.flat_map(|value| value.taint().iter().cloned()).collect()
}

pub fn created(values: &[Flow]) -> Ids {
    values
        .iter()
        .flat_map(|value| value.alias().iter().filter(|found| found.starts_with(NEW)).cloned())
        .collect()
}

/// `Aliases.staticField`: the class's simple binary name (after the last `/`) and the field.
pub fn static_field(owner: &str, name: &str) -> Id {
    id(format!("{STATIC}{}.{name}", owner.rsplit('/').next().unwrap_or(owner)))
}

#[cfg(test)]
mod tests {
    use super::{Flow, Holder, Ids, id};

    fn ids(found: &[&str]) -> Ids {
        found.iter().map(|one| id(*one)).collect()
    }

    /// #4049: what a static singleton's field or method hands out of its own state is the singleton, not the static
    /// field: `Locator.shared.rows().put(userId, details)` still reports, through the request-derived key, while a
    /// write under a constant key is the singleton's own shared state.
    #[test]
    fn a_field_handed_out_by_a_method_of_a_static_singleton_is_the_singleton() {
        let receiver = Flow::new(1, Ids::new(), ids(&["static:Locator.shared"]));
        let holder = |owner: &'static str| Holder {
            owner,
            stateful: &|_| false,
        };
        assert_eq!(
            holder("Store").held(&ids(&["field:rows"]), std::slice::from_ref(&receiver), true),
            ids(&["singleton:Locator.shared"])
        );
        assert_eq!(
            holder("Cell").field_of(receiver.alias(), "value"),
            ids(&["singleton:Locator.shared"])
        );
        let reached = Flow::new(1, Ids::new(), ids(&["singleton:Locator.shared"]));
        assert_eq!(
            holder("Cell").field_of(reached.alias(), "value"),
            ids(&["singleton:Locator.shared"])
        );
        let own = Flow::new(1, Ids::new(), ids(&["new:4"]));
        assert_eq!(
            holder("Store").held(&ids(&["field:rows"]), &[own], true),
            ids(&["new:4"])
        );
    }
}
