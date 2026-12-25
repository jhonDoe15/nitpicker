//! Where the elements that a piece of code reads come from: followed inwards, from the reader through the props and
//! parameters it gets them by, to the elements that the callers write. When every source is known, the code reads
//! these elements and no others.
mod names;
mod props;
mod trace;
mod uses;
mod values;

pub use values::KEEPING;

use super::Analysis;
use names::{Names, Place};
use trace::Trace;

pub struct Origins {
    names: Names,
}

impl Origins {
    pub fn of_project(analysis: &mut Analysis) -> Result<Origins, String> {
        Ok(Origins { names: Names::of_project(analysis)? })
    }

    /// The components whose elements `node`, an expression or a pattern, can be; none when some may come from code
    /// that is not followed.
    pub fn targets_of(&self, analysis: &mut Analysis, path: &str, node: u32) -> Result<Option<Vec<usize>>, String> {
        let place = Place { path: path.into(), node };
        let Some(tags) = Trace::new(analysis, &self.names).elements_of(place)? else { return Ok(None) };
        let mut targets = Vec::new();
        for tag in tags {
            let table = analysis.table(&tag.path)?;
            let Some(name) = table.child(tag.node, "tagName") else { continue };
            targets.extend(super::resolve::target_of(analysis, &tag.path, &table, name)?);
        }
        Ok(Some(targets))
    }
}
