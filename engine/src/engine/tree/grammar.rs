//! The names of a grammar's kinds and fields by their numbers, read from the parser library once per grammar.
use super::Language;
use std::sync::Mutex;
use std::sync::PoisonError;

pub struct Grammar {
    pub language: Language,
    kinds: Vec<&'static str>,
    named: Vec<bool>,
    fields: Vec<&'static str>,
}

static KNOWN: Mutex<Vec<&'static Grammar>> = Mutex::new(Vec::new());

fn kept(name: Option<&str>) -> &'static str {
    Box::leak(name.unwrap_or_default().to_string().into_boxed_str())
}

impl Grammar {
    pub fn of(language: &Language) -> &'static Grammar {
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = known.iter().find(|grammar| grammar.language == *language) {
            return found;
        }
        let kinds = 0..language.node_kind_count() as u16;
        let fields = 0..=language.field_count() as u16;
        assert!(
            u8::try_from(language.field_count()).is_ok(),
            "an entry keeps its field in one byte"
        );
        let made: &'static Grammar = Box::leak(Box::new(Grammar {
            language: language.clone(),
            kinds: kinds.clone().map(|id| kept(language.node_kind_for_id(id))).collect(),
            named: kinds.map(|id| language.node_kind_is_named(id)).collect(),
            fields: fields.map(|id| kept(language.field_name_for_id(id))).collect(),
        }));
        known.push(made);
        made
    }

    /// The one id past the table is that of an `ERROR` node.
    #[inline]
    pub fn kind(&self, id: u16) -> &'static str {
        self.kinds.get(usize::from(id)).copied().unwrap_or("ERROR")
    }

    pub fn is_named(&self, id: u16) -> bool {
        self.named.get(usize::from(id)).copied().unwrap_or(true)
    }

    #[inline]
    pub fn field(&self, id: u8) -> &'static str {
        self.fields[usize::from(id)]
    }
}
