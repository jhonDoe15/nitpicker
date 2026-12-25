use super::WildcardNames;
use std::collections::HashSet;

/// Adds to `found` what `search` gives for the simple names of its classes until no new class turns up. Each name is
/// searched once. `None` when a search gives `None` for a file.
pub(super) fn settled(
    mut found: WildcardNames,
    search: impl Fn(&HashSet<String>) -> Vec<Option<WildcardNames>>,
) -> Option<WildcardNames> {
    let mut searched = HashSet::new();
    loop {
        let simple = found.classes.iter().map(|name| name.rsplit('.').next().unwrap_or(name));
        let dirty: HashSet<String> = simple
            .filter(|name| !searched.contains(*name))
            .map(String::from)
            .collect();
        if dirty.is_empty() {
            found.names.extend(searched);
            return Some(found);
        }
        for more in search(&dirty) {
            let more = more?;
            found.names.extend(more.names);
            found.classes.extend(more.classes);
        }
        searched.extend(dirty);
    }
}

#[cfg(test)]
mod tests {
    use super::{WildcardNames, settled};
    use std::cell::RefCell;

    fn names(members: &[&str], classes: &[&str]) -> WildcardNames {
        let owned = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        WildcardNames {
            names: owned(members),
            classes: owned(classes),
        }
    }

    #[test]
    fn a_later_round_searches_only_the_names_that_are_new() {
        let rounds = RefCell::new(Vec::new());
        let found = settled(names(&["put"], &["shop.Box"]), |dirty| {
            let mut asked: Vec<String> = dirty.iter().cloned().collect();
            asked.sort();
            rounds.borrow_mut().push(asked);
            let more = if dirty.contains("Box") {
                names(&["fill"], &["shop.Crate", "shop.Box", "other.Lid"])
            } else {
                names(&[], &["shop.Box", "more.Lid"])
            };
            vec![Some(more), Some(WildcardNames::default())]
        });
        assert_eq!(rounds.into_inner(), [vec!["Box"], vec!["Crate", "Lid"]]);
        assert_eq!(
            found,
            Some(names(
                &["put", "fill", "Box", "Crate", "Lid"],
                &["shop.Box", "shop.Crate", "other.Lid", "more.Lid"]
            ))
        );
    }

    #[test]
    fn nothing_is_known_when_one_file_cannot_be_judged() {
        assert_eq!(
            settled(names(&[], &["shop.Box"]), |_| vec![Some(names(&["fill"], &[])), None]),
            None
        );
    }
}
