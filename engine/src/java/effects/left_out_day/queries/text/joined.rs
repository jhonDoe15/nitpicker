use super::written::Compared;
use regex::Regex;
use std::sync::LazyLock;

const MOST: usize = 60;
static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[()]|\bor\b|\bunion\b").expect("pattern"));

fn row(column: &str) -> Option<String> {
    column.rsplit_once('.').map(|(row, _)| row.to_ascii_lowercase())
}

fn both_hold(text: &str, first: usize, second: usize) -> bool {
    let between = &text[first.min(second)..first.max(second)];
    let (mut depth, mut shared, mut either) = (0, 0, false);
    for mark in MARK.find_iter(between) {
        match mark.as_str() {
            "(" => depth += 1,
            ")" => {
                depth -= 1;
                if depth < shared {
                    (shared, either) = (depth, false);
                }
            }
            _ => either |= depth == shared,
        }
    }
    !either
}

pub fn group(text: &str, found: &mut Vec<Compared>) {
    if found.len() > MOST {
        found.clear();
    }
    for at in 0..found.len() {
        let (known, rest) = found.split_at_mut(at);
        let own = &mut rest[0];
        let joins = |other: &Compared| row(&other.column) == row(&own.column) && both_hold(text, other.at, own.at);
        let groups = known.iter().map(|one| one.group).max().map_or(0, |last| last + 1);
        let fits = |group: &usize| known.iter().filter(|one| one.group == *group).all(joins);
        own.group = (0..groups).find(fits).unwrap_or(groups);
    }
}

#[cfg(test)]
mod tests {
    use super::super::written::compared;

    fn groups(text: &str) -> Vec<usize> {
        compared(text).iter().map(|one| one.group).collect()
    }

    #[test]
    fn comparisons_that_hold_together() {
        assert_eq!(groups("where p.at >= :a and p.at <= :b"), [0, 0]);
        assert_eq!(
            groups("where (:a is null or p.at >= :a) and (:b is null or p.at <= :b)"),
            [0, 0]
        );
        assert_eq!(
            groups("where p.at >= :a and (p.kind = 1 or p.kind = 2) and p.at <= :b"),
            [0, 0]
        );
    }

    #[test]
    fn comparisons_of_other_rows_or_of_either_side() {
        assert_eq!(groups("where p.at >= :a or p.at <= :b"), [0, 1]);
        assert_eq!(groups("where (p.at >= :a) or (p.at <= :b)"), [0, 1]);
        assert_eq!(
            groups("where c.at < :a and p.id not in (select d.id from Clean d where d.at > :a)"),
            [0, 1]
        );
        assert_eq!(
            groups("where (p.at between :a and :b) or (p.at between :c and :d)"),
            [0, 0, 1, 1]
        );
    }
}
