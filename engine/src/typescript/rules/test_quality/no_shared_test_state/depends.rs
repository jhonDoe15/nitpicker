//! Which tests change a shared value and which of the others read it.
use std::collections::HashSet;

/// One use of the value by a test, in the order the test runs them.
pub struct Step {
    pub test: u32,
    pub changes: bool,
    pub whole: bool,
    pub sets: bool,
    pub property: Option<String>,
    pub last: bool,
    pub read: bool,
}

/// Whether one test reads what another one leaves behind.
pub fn depends(steps: impl Iterator<Item = Step>) -> bool {
    let (mut changing, mut reading) = (HashSet::new(), HashSet::new());
    let (mut used, mut own_start, mut cleaned) = (HashSet::new(), HashSet::new(), HashSet::new());
    let (mut touched, mut set_first) = (HashSet::new(), HashSet::new());
    for step in steps {
        if used.insert(step.test) && step.whole {
            own_start.insert(step.test);
        }
        if step.whole && step.last {
            cleaned.insert(step.test);
        }
        if step.changes {
            changing.insert(step.test);
        }
        let property = step.property.map(|property| (step.test, property));
        let own = property.is_some_and(|property| {
            if touched.insert(property.clone()) && step.sets {
                set_first.insert(property.clone());
            }
            set_first.contains(&property)
        });
        if step.read && !own {
            reading.insert(step.test);
        }
    }
    changing
        .difference(&cleaned)
        .any(|changer| reading.difference(&own_start).any(|reader| reader != changer))
}
