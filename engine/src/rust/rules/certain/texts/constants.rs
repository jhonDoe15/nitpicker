//! The text constants of the project's modules, by the file that holds them and their name.
use super::names::{Constant, file_of, is_constant, is_optional};
use super::{Reader, Text};
use crate::rust::rules::support::View;
use std::cell::Cell;
use std::collections::HashMap;

/// How many constants one text may read, and how long it may get.
const STEPS: usize = 400;
const LONGEST: usize = 100_000;

/// The text of each constant; `None` for one whose text the source does not say, that only some builds have, or whose
/// name the file gives to two constants.
#[derive(Default)]
pub struct Constants(HashMap<Constant, Option<Text>>);

impl Constants {
    pub fn read(&mut self, view: &View) {
        let file = file_of(view);
        let in_block = |item: u32| view.parent(item).is_some_and(|holder| view.kind(holder) == "block");
        for item in view.all().filter(|node| is_constant(view, *node) && !in_block(*node)) {
            let Some(name) = view.field(item, "name") else { continue };
            let text = Some(item).filter(|item| !is_optional(view, *item));
            let text = text.and_then(|item| Reader::new(view).constant(item));
            let key = (file.clone(), view.text(name).to_string());
            let twice = self.0.contains_key(&key);
            self.0.insert(key, text.filter(|_| !twice));
        }
    }

    pub fn text(&self, text: &Text) -> Option<String> {
        let mut found = String::new();
        self.add(text, &Cell::new(STEPS), &mut found)?;
        Some(found)
    }

    fn add(&self, text: &Text, left: &Cell<usize>, found: &mut String) -> Option<()> {
        left.set(left.get().checked_sub(1)?);
        match text {
            Text::Known(known) => found.push_str(known),
            Text::Constant(name) => self.add(self.0.get(name)?.as_ref()?, left, found)?,
            Text::Joined(parts) => {
                for part in parts {
                    self.add(part, left, found)?;
                }
            }
        }
        (found.len() <= LONGEST).then_some(())
    }
}
