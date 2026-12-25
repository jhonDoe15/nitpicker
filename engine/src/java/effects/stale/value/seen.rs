//! What the code does with an entity, and what an object made from the entity still tells about it.
use std::collections::HashSet;

pub type Fields = HashSet<String>;

#[derive(Debug, Default, Clone)]
pub struct Seen {
    pub reads: Fields,
    pub writes: Fields,
    /// Any field may have been set, or the row read again.
    pub rewritten: bool,
    /// The entity went to a library, a field, a collection or a text.
    pub escapes: bool,
    pub returned: bool,
    /// The fields of the entity that went into an object the method returns.
    pub carries: Fields,
}

/// What an instruction that takes the entity gives.
pub enum Given {
    Nothing,
    Same,
    /// An object made from these fields of the entity.
    Copy(Fields),
}

impl Seen {
    /// Takes in what a called method does with the entity; what that method returns is not part of it.
    pub fn add(&mut self, other: &Seen) {
        self.reads.extend(other.reads.iter().cloned());
        self.writes.extend(other.writes.iter().cloned());
        self.rewritten |= other.rewritten;
        self.escapes |= other.escapes;
    }

    /// Takes in what the code does with an object made from `fields` of the entity. Its fields are known by the names
    /// they have in the entity; one set on the object no longer tells the value of the entity.
    pub fn through(&mut self, fields: &Fields, copy: &Seen) {
        let carried = || fields.difference(&copy.writes);
        let whole = |all: bool, some: &Fields| -> Vec<String> {
            carried()
                .filter(|field| all || some.contains(*field))
                .cloned()
                .collect()
        };
        self.reads.extend(whole(copy.escapes, &copy.reads));
        self.carries.extend(whole(copy.returned, &copy.carries));
    }

    pub fn unknown() -> Seen {
        Seen {
            escapes: true,
            ..Seen::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Fields, Seen};

    fn fields(names: &[&str]) -> Fields {
        names.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn a_copy_tells_only_the_fields_it_holds() {
        let copy = Seen {
            reads: fields(&["title", "text"]),
            ..Seen::default()
        };
        let mut seen = Seen::default();
        seen.through(&fields(&["title", "owner"]), &copy);
        assert_eq!((seen.reads, seen.carries), (fields(&["title"]), fields(&[])));
    }

    #[test]
    fn a_returned_copy_carries_what_was_not_set_again() {
        let copy = Seen {
            returned: true,
            writes: fields(&["title"]),
            ..Seen::default()
        };
        let mut seen = Seen::default();
        seen.through(&fields(&["title", "owner"]), &copy);
        assert_eq!((seen.reads, seen.carries), (fields(&[]), fields(&["owner"])));
    }
}
