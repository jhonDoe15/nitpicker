//! PMD's own functions and the ones about the item in focus.
use super::super::super::eval::written_number;
use super::super::super::value::{Item, Seq};
use super::super::types::dotted;
use super::Call;
use crate::java::pmd::tree::Value;

impl Call<'_, '_, '_> {
    pub fn on_nodes(&self) -> Option<Seq> {
        let (machine, focus) = (self.machine, self.focus);
        Some(match self.key() {
            // PMD takes a nested class by its binary name (`Outer$Inner`) or its canonical name (`Outer.Inner`).
            ("pmd-java:typeIs", 1) => Seq::flag(machine.type_is(focus, &self.text(0), false)),
            ("pmd-java:typeIsExactly", 1) => Seq::flag(machine.type_is(focus, &self.text(0), true)),
            ("pmd-java:matchesSig", 1) => Seq::flag(machine.matches_sig(focus, &dotted(&self.text(0)))),
            ("pmd-java:modifiers", 0) => self.modifiers("EffectiveModifiers"),
            ("pmd-java:explicitModifiers", 0) => self.modifiers("ExplicitModifiers"),
            ("pmd-java:hasAnnotation", 1) => Seq::flag(machine.has_annotation(focus, &self.text(0))),
            ("pmd-java:nodeIs", 1) => Seq::flag(machine.node_is(focus, &self.text(0))),
            ("position", 0) => Seq::whole(focus.position as i64),
            ("last", 0) => Seq::whole(focus.size as i64),
            ("name" | "local-name", 0) => Seq::owned(self.name_of(focus.item)),
            ("name" | "local-name", 1) => Seq::owned(self.name_of(self.first(0))),
            ("root", 0 | 1) => match self.argument_or_own().items().first() {
                Some(Item::Node(_) | Item::Attr(..) | Item::Doc) => Seq::One(Item::Doc),
                Some(other) => Seq::One(other.clone()),
                None => Seq::Empty,
            },
            ("number" | "xs:double" | "xs:decimal" | "xs:float", 0 | 1) => self.real(),
            ("xs:integer" | "xs:int" | "xs:long", 1) => self.whole(),
            ("xs:boolean", 1) => match self.atom(0) {
                Some(Item::Text(written)) => Seq::flag(matches!(written.trim(), "true" | "1")),
                Some(other) => Seq::flag(machine.truth(&Seq::One(other))),
                None => Seq::Empty,
            },
            _ => return None,
        })
    }

    fn modifiers(&self, key: &str) -> Seq {
        let Some(Item::Node(id)) = self.focus.item else {
            return Seq::Empty;
        };
        let machine = self.machine;
        let list = machine
            .modifier_owner(*id)
            .and_then(|owner| machine.kid(owner, &["ModifierList"]));
        match list.and_then(|list| machine.tree.attribute(machine.file, list, key)) {
            Some(Value::List(all)) => Seq::from(all.iter().map(|entry| Item::text(entry)).collect()),
            _ => Seq::Empty,
        }
    }

    fn name_of(&self, item: Option<&Item>) -> String {
        match item {
            Some(Item::Node(id)) => self.machine.tree.nodes[*id as usize].name.to_string(),
            Some(Item::Attr(_, key)) => key.to_string(),
            Some(Item::Xml(xml)) => xml.name.to_string(),
            _ => String::new(),
        }
    }

    /// The argument as a floating point number; `number` gives NaN where the types fail.
    fn real(&self) -> Seq {
        let is_lenient = self.name == "number";
        match self.machine.atoms(&self.argument_or_own()).first() {
            Some(Item::Text(written)) if !is_lenient && written_number(written).is_none() => {
                self.machine.fail(|| format!("{written:?} is not a number"))
            }
            Some(atom) => Seq::One(Item::Real(self.machine.number_of(atom))),
            None if is_lenient => Seq::One(Item::Real(f64::NAN)),
            None => Seq::Empty,
        }
    }

    fn whole(&self) -> Seq {
        match self.atom(0) {
            Some(Item::Whole(whole)) => Seq::whole(whole),
            Some(Item::Text(written)) => match written.trim().parse::<i64>() {
                Ok(whole) => Seq::whole(whole),
                Err(_) => self.machine.fail(|| format!("not a whole number: {written}")),
            },
            Some(other) => Seq::whole(self.machine.number_of(&other).trunc() as i64),
            None => Seq::Empty,
        }
    }
}
