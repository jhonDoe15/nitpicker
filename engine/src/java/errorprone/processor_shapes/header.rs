//! The superclass, the interfaces and the class's own `final`, `abstract`, `static` and visibility, against the source.
use super::super::processor_audit::TYPE_KINDS;
use super::access::{ACC_ABSTRACT, VISIBILITY, in_interface};
use super::{Shapes, same_name};
use crate::java::helpers::has_modifier;
use crate::java::types::compiled::{ACC_FINAL, ACC_PRIVATE, ACC_PROTECTED, ACC_PUBLIC, ACC_STATIC};
use crate::java::types::model::OBJECT;

const WORDS: [(&str, u16); 4] = [
    ("public", ACC_PUBLIC),
    ("private", ACC_PRIVATE),
    ("protected", ACC_PROTECTED),
    ("static", ACC_STATIC),
];

fn dotted(name: &String) -> String {
    name.replace('$', ".")
}

impl Shapes<'_, '_> {
    /// Anonymous classes and enum constant bodies extend what they instantiate, so they have no header to compare.
    pub fn header(&self) -> Option<String> {
        if !TYPE_KINDS.contains(&self.declaration.kind()) {
            return None;
        }
        self.supertypes()
            .or_else(|| self.differs_in_access().then(|| "class access".to_string()))
    }

    fn supertypes(&self) -> Option<String> {
        let (info, class) = (self.info, self.class);
        let wanted = match self.declaration.kind() {
            "class_declaration" => info.superclass.as_deref().unwrap_or(OBJECT),
            "enum_declaration" => "java.lang.Enum",
            "record_declaration" => "java.lang.Record",
            _ => OBJECT,
        };
        let superclass = class.superclass.as_ref().map_or_default(dotted);
        if !same_name(wanted, &superclass) {
            return Some(format!("superclass {superclass}"));
        }
        let interfaces: Vec<String> = class.interfaces.iter().map(dotted).collect();
        let mut pairs = info.interfaces.iter().zip(&interfaces);
        let listed =
            interfaces.len() == info.interfaces.len() && pairs.all(|(written, found)| same_name(written, found));
        (!listed).then(|| format!("interfaces {}", interfaces.join(",")))
    }

    fn differs_in_access(&self) -> bool {
        let checked = self.checked_access();
        let access = self.class.nested.unwrap_or(self.class.access);
        access & checked != self.expected_access() & checked
    }

    /// The access bits the source decides; local classes carry no visibility.
    fn checked_access(&self) -> u16 {
        let own = if self.declaration.kind() == "enum_declaration" {
            0
        } else {
            ACC_FINAL | ACC_ABSTRACT
        };
        let around = match self.class.nested {
            _ if self.local => 0,
            Some(_) => VISIBILITY | ACC_STATIC,
            None => ACC_PUBLIC,
        };
        // Lombok sets `final` and `static` (`@Value`, `@UtilityClass`): the class file says which.
        let left_out = if self.follows { ACC_FINAL | ACC_STATIC } else { 0 };
        (own | around) & !left_out
    }

    fn expected_access(&self) -> u16 {
        let kind = self.declaration.kind();
        let has = |word: &str| has_modifier(self.declaration, word);
        let is_interface = matches!(kind, "interface_declaration" | "annotation_type_declaration");
        let written = WORDS.iter().filter(|(word, _)| has(word));
        let mut expected = written.fold(0, |all, (_, bit)| all | bit);
        if has("final") || kind == "record_declaration" {
            expected |= ACC_FINAL;
        }
        if has("abstract") || is_interface {
            expected |= ACC_ABSTRACT;
        }
        if self.class.nested.is_none() {
            return expected;
        }
        let in_interface = in_interface(self.declaration);
        if in_interface {
            expected |= ACC_PUBLIC;
        }
        if in_interface || is_interface || matches!(kind, "enum_declaration" | "record_declaration") {
            expected |= ACC_STATIC;
        }
        expected
    }
}
