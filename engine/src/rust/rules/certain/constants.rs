//! The text constants of the project by the path the crate model gives them.
use super::text::{Reader, Text};
use crate::rust::crates::module_name;
use crate::rust::rules::support::View;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::Path;

/// How many constants one text may read, and how long it may get.
const STEPS: usize = 400;
const LONGEST: usize = 100_000;

/// The text of each constant; `None` for one whose text the source does not say, or that is written twice.
#[derive(Default)]
pub struct Constants(HashMap<String, Option<Text>>);

/// The module of a constant, when it is an item of the file or of its inline modules.
fn module_of(view: &View, file: &str, item: u32) -> Option<String> {
    let mut inline = Vec::new();
    let mut at = view.parent(item);
    while let Some(outer) = at {
        match view.kind(outer) {
            "mod_item" => inline.push(view.text(view.field(outer, "name")?)),
            "source_file" => break,
            "declaration_list" => {}
            _ => return None,
        }
        at = view.parent(outer);
    }
    inline.push(file);
    inline.reverse();
    Some(inline.join("::"))
}

impl Constants {
    pub fn read(&mut self, view: &View) {
        let Some(file) = module_name(Path::new(&view.file.path)) else {
            return;
        };
        for item in view
            .all()
            .filter(|node| matches!(view.kind(*node), "const_item" | "static_item"))
        {
            let named = module_of(view, &file, item).zip(view.field(item, "name"));
            let Some((module, name)) = named else { continue };
            let fixed = view
                .children(item)
                .iter()
                .all(|part| view.kind(*part) != "mutable_specifier");
            let text = view
                .field(item, "value")
                .filter(|_| fixed)
                .and_then(|value| Reader::new(view).read(value));
            let path = format!("{module}::{}", view.text(name));
            let twice = self.0.contains_key(&path);
            self.0.insert(path, text.filter(|_| !twice));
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
            Text::Constant(path) => self.add(self.0.get(path)?.as_ref()?, left, found)?,
            Text::Joined(parts) => {
                for part in parts {
                    self.add(part, left, found)?;
                }
            }
        }
        (found.len() <= LONGEST).then_some(())
    }
}
