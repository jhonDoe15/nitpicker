use super::super::data::{Change, Library};
use super::super::walk::{Site, Walk};
use super::{Finding, Reason};
use crate::java::effects::lost_update::values::Value;

impl Walk<'_> {
    pub(super) fn lowest(&self, write: Site, sum: usize) -> Site {
        let around = self.callers(Site { frame: sum, index: 0 });
        let shared = |site: &Site| around.iter().any(|one| one.frame == site.frame);
        self.callers(write).into_iter().find(shared).unwrap_or(write)
    }

    pub(super) fn place(&self, change: &Change, sum: usize) -> Site {
        let mut site = self.lowest(change.at, sum);
        while let Some(caller) = self.frames[site.frame].caller {
            let this = &self.frames[site.frame].this;
            if *this == Value::Unknown || *this != change.object {
                break;
            }
            site = caller;
        }
        site
    }

    pub(super) fn add_finding(
        &mut self,
        at: Site,
        (value, column): (String, String),
        library: Library,
        reason: Reason,
        stored: Option<Site>,
    ) {
        let flow = self.frames[at.frame].flow.clone();
        let known = self
            .found
            .iter_mut()
            .find(|one| one.flow.id == flow.id && one.index == at.index);
        match known {
            Some(found) if found.values.contains(&value) => {}
            Some(found) => {
                found.values.push(value);
                found.columns.push(column);
            }
            None => {
                let stored = stored.map(|site| (self.frames[site.frame].flow.clone(), site.index));
                let (values, columns) = (vec![value], vec![column]);
                self.found.push(Finding {
                    flow,
                    index: at.index,
                    values,
                    columns,
                    library,
                    reason,
                    stored,
                });
            }
        }
    }
}
