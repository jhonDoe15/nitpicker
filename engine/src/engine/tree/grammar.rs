//! The names of a grammar's kinds and fields by their numbers, read from the parser library once per grammar.
use super::Language;
use std::sync::Mutex;
use std::sync::PoisonError;

pub struct Grammar {
    pub language: Language,
    kinds: Vec<&'static str>,
    named: Vec<bool>,
    fields: Vec<&'static str>,
    field_keys: Vec<u128>,
}

/// A name as one number: its length and first 15 bytes. Two names of up to 15 bytes are equal when their keys are.
#[inline]
fn key(name: &str) -> u128 {
    let kept = name.len().min(KEY_BYTES);
    let mut bytes = [0; 16];
    bytes[..kept].copy_from_slice(&name.as_bytes()[..kept]);
    bytes[KEY_BYTES] = u8::try_from(name.len()).unwrap_or(u8::MAX);
    u128::from_le_bytes(bytes)
}

const KEY_BYTES: usize = 15;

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
        let fields: Vec<&'static str> = (0..=u16::try_from(language.field_count()).unwrap_or(u16::MAX))
            .map(|id| kept(language.field_name_for_id(id)))
            .collect();
        assert!(
            u8::try_from(language.field_count()).is_ok(),
            "an entry keeps its field in one byte"
        );
        let made: &'static Grammar = Box::leak(Box::new(Grammar {
            language: language.clone(),
            kinds: kinds.clone().map(|id| kept(language.node_kind_for_id(id))).collect(),
            named: kinds.map(|id| language.node_kind_is_named(id)).collect(),
            field_keys: fields.iter().map(|name| key(name)).collect(),
            fields,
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

    /// Whether a field has the name.
    #[inline]
    pub fn field_is(&self, name: &str) -> impl Fn(u8) -> bool {
        let wanted = key(name);
        move |id| {
            self.field_keys[usize::from(id)] == wanted
                && (name.len() <= KEY_BYTES || self.fields[usize::from(id)] == name)
        }
    }
}
