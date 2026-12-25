//! Where the elements that a piece of code reads come from: followed inwards, from the reader through the props and
//! parameters it gets them by, to the elements that the callers write. When every source is known, the code reads
//! these elements and no others.
mod changes;
mod clones;
mod names;
mod props;
mod trace;
mod values;

pub use values::KEEPING;

use super::Analysis;
use clones::settle_clones;
use names::{Names, Place};
use trace::Trace;

/// The components whose elements a value can be.
pub struct Targets {
    pub known: Vec<usize>,
    /// Whether it can also be elements of code that is not followed.
    pub is_open: bool,
}

pub struct Origins {
    names: Names,
}

impl Origins {
    pub fn of_project(analysis: &mut Analysis) -> Result<Origins, String> {
        let mut names = Names::of_project(analysis)?;
        settle_clones(analysis, &mut names)?;
        Ok(Origins { names })
    }

    /// Every use of a function of the project by its name; none for one that is not known by a name everywhere.
    pub fn places_of(
        &mut self,
        analysis: &mut Analysis,
        (path, declaration): &(String, u32),
    ) -> Result<Option<Vec<(String, u32)>>, String> {
        let place = Place {
            path: path.as_str().into(),
            node: *declaration,
        };
        let name = analysis.table(path)?.child(*declaration, "name");
        let found = self.names.places_of(analysis, &place, name)?;
        Ok(found.map(|found| {
            let places = found.into_iter();
            places.map(|place| (place.path.to_string(), place.node)).collect()
        }))
    }

    /// The components whose elements `node`, an expression or a pattern, can be.
    pub fn targets_of(&mut self, analysis: &mut Analysis, path: &str, node: u32) -> Result<Targets, String> {
        let sources = Trace::new(analysis, &mut self.names).sources_of(Place {
            path: path.into(),
            node,
        })?;
        let mut known = Vec::new();
        for tag in sources.elements {
            let table = analysis.table(&tag.path)?;
            let Some(name) = table.child(tag.node, "tagName") else {
                continue;
            };
            known.extend(super::resolve::target_of(analysis, &tag.path, &table, name)?);
        }
        Ok(Targets {
            known,
            is_open: sources.is_open,
        })
    }
}
