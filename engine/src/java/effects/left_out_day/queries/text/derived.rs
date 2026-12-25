use super::Bound;

const STARTS: &[&str] = &[
    "find", "get", "read", "query", "search", "stream", "count", "exists", "delete", "remove",
];
const NO_VALUE: &[&str] = &[
    "IsNull",
    "IsNotNull",
    "NotNull",
    "Null",
    "IsTrue",
    "True",
    "IsFalse",
    "False",
    "IsEmpty",
    "IsNotEmpty",
    "Empty",
];
const FIRST: &[&str] = &["GreaterThanEqual", "GreaterThan", "After"];
const LAST: &[&str] = &["LessThanEqual", "LessThan", "Before"];

#[derive(Debug, PartialEq)]
pub struct Part<'n> {
    pub property: &'n str,
    pub bound: Bound,
    pub position: usize,
}

fn split<'n>(text: &'n str, word: &str) -> Vec<&'n str> {
    let (mut parts, mut from) = (Vec::new(), 0);
    for (at, _) in text.match_indices(word) {
        let next = text[at + word.len()..].starts_with(|letter: char| letter.is_uppercase());
        if at > from && next {
            parts.push(&text[from..at]);
            from = at + word.len();
        }
    }
    parts.push(&text[from..]);
    parts
}

fn without<'n>(part: &'n str, ends: &[&'n str]) -> Option<(&'n str, &'n str)> {
    let found = ends
        .iter()
        .find_map(|end| part.strip_suffix(end).map(|rest| (rest, *end)))?;
    let property = found.0.strip_suffix("Is").unwrap_or(found.0);
    (!property.is_empty()).then_some((property, found.1))
}

pub fn parts(name: &str, open_between: bool) -> Vec<Vec<Part<'_>>> {
    let known = STARTS.iter().any(|start| name.starts_with(start));
    let Some(at) = name.find("By").filter(|_| known) else {
        return Vec::new();
    };
    let conditions = split(&name[at + 2..], "OrderBy")[0];
    let mut position = 0;
    let mut groups = Vec::new();
    for group in split(conditions, "Or") {
        let mut found = Vec::new();
        for part in split(group, "And") {
            if without(part, NO_VALUE).is_some() {
                continue;
            }
            let mut add = |property, bound, position| {
                found.push(Part {
                    property,
                    bound,
                    position,
                });
            };
            if let Some((property, _)) = without(part, &["Between"]) {
                if !property.ends_with("Not") {
                    add(property, Bound::First, position);
                    add(
                        property,
                        Bound::Last {
                            included: !open_between,
                        },
                        position + 1,
                    );
                }
                position += 1;
            } else if let Some((property, _)) = without(part, FIRST) {
                add(property, Bound::First, position);
            } else if let Some((property, end)) = without(part, LAST) {
                add(
                    property,
                    Bound::Last {
                        included: end == "LessThanEqual",
                    },
                    position,
                );
            }
            position += 1;
        }
        groups.push(found);
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str) -> Vec<Vec<(&str, Bound, usize)>> {
        let one = |part: Part<'static>| (part.property, part.bound, part.position);
        let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
        let groups = parts(leaked, false).into_iter();
        groups
            .map(|group| group.into_iter().map(one).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    }

    const CLOSED: Bound = Bound::Last { included: true };
    const OPEN: Bound = Bound::Last { included: false };

    #[test]
    fn places_of_the_bounds() {
        let between = vec![vec![("PaidAt", Bound::First, 1), ("PaidAt", CLOSED, 2)]];
        assert_eq!(read("findByIdAndPaidAtBetweenOrderByPaidAtDesc"), between);
        assert_eq!(read("countByDeletedIsNullAndIdAndPaidAtBetween"), between);
        let pair = vec![vec![("PaidAt", Bound::First, 0), ("PaidAt", OPEN, 1)]];
        assert_eq!(read("findByPaidAtGreaterThanEqualAndPaidAtLessThan"), pair);
        assert_eq!(read("findByPaidAtIsAfterAndPaidAtIsBefore"), pair);
    }

    #[test]
    fn names_that_hold_no_range() {
        assert_eq!(read("findByPaidAtNotBetween"), vec![vec![]]);
        assert_eq!(read("savePaidAtBetween"), Vec::<Vec<_>>::new());
        let either = read("findByPaidAtAfterOrOrderDateLessThanEqual");
        assert_eq!(
            either,
            vec![vec![("PaidAt", Bound::First, 0)], vec![("OrderDate", CLOSED, 1)]]
        );
        assert!(
            parts("findByPaidAtBetween", true)[0]
                .iter()
                .any(|part| part.bound == OPEN)
        );
    }
}
