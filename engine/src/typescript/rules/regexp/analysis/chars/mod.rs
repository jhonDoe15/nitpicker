//! Character sets as refa 0.12.1 (MIT) holds them for regexp-ast-analysis: sorted, merged ranges of code points up to
//! a maximum of 0xFFFF or 0x10FFFF, with refa's own case folding and Unicode property tables, so that the sets the
//! rules compare and print are refa's to the code point.
pub mod element;
pub mod env;
pub mod print;
pub mod tables;
pub mod unicode_set;

/// A refa `CharSet`.
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct CharSet {
    pub max: u32,
    pub ranges: Vec<(u32, u32)>,
}

impl CharSet {
    pub fn empty(max: u32) -> CharSet {
        CharSet {
            max,
            ranges: Vec::new(),
        }
    }

    pub fn all(max: u32) -> CharSet {
        CharSet {
            max,
            ranges: vec![(0, max)],
        }
    }

    /// The set of the given ranges, sorted and merged; ranges past the maximum are cut.
    pub fn of(max: u32, ranges: impl IntoIterator<Item = (u32, u32)>) -> CharSet {
        let mut sorted: Vec<(u32, u32)> = ranges
            .into_iter()
            .filter(|(low, _)| *low <= max)
            .map(|(low, high)| (low, high.min(max)))
            .collect();
        sorted.sort_unstable();
        let mut merged: Vec<(u32, u32)> = Vec::with_capacity(sorted.len());
        for (low, high) in sorted {
            match merged.last_mut() {
                Some(last) if low <= last.1.saturating_add(1) => last.1 = last.1.max(high),
                _ => merged.push((low, high)),
            }
        }
        CharSet { max, ranges: merged }
    }

    pub fn of_chars(max: u32, chars: impl IntoIterator<Item = u32>) -> CharSet {
        CharSet::of(max, chars.into_iter().map(|code| (code, code)))
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub fn is_all(&self) -> bool {
        self.ranges.len() == 1 && self.ranges[0] == (0, self.max)
    }

    /// The number of characters.
    pub fn size(&self) -> u64 {
        self.ranges.iter().map(|(low, high)| u64::from(high - low) + 1).sum()
    }

    pub fn has(&self, code: u32) -> bool {
        self.ranges
            .binary_search_by(|(low, high)| {
                if *high < code {
                    std::cmp::Ordering::Less
                } else if *low > code {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .is_ok()
    }

    pub fn union(&self, other: &CharSet) -> CharSet {
        CharSet::of(
            self.max.max(other.max),
            self.ranges.iter().chain(&other.ranges).copied(),
        )
    }

    pub fn negate(&self) -> CharSet {
        let mut ranges = Vec::with_capacity(self.ranges.len() + 1);
        let mut next = 0u32;
        for (low, high) in &self.ranges {
            if *low > next {
                ranges.push((next, low - 1));
            }
            next = high + 1;
        }
        if next <= self.max {
            ranges.push((next, self.max));
        }
        CharSet { max: self.max, ranges }
    }

    pub fn intersect(&self, other: &CharSet) -> CharSet {
        let mut ranges = Vec::new();
        let (mut one, mut two) = (0, 0);
        while one < self.ranges.len() && two < other.ranges.len() {
            let (low_one, high_one) = self.ranges[one];
            let (low_two, high_two) = other.ranges[two];
            let (low, high) = (low_one.max(low_two), high_one.min(high_two));
            if low <= high {
                ranges.push((low, high));
            }
            if high_one < high_two { one += 1 } else { two += 1 }
        }
        CharSet { max: self.max, ranges }
    }

    pub fn without(&self, other: &CharSet) -> CharSet {
        self.intersect(
            &CharSet {
                max: self.max,
                ranges: other.ranges.clone(),
            }
            .negate(),
        )
    }

    pub fn is_disjoint_with(&self, other: &CharSet) -> bool {
        let (mut one, mut two) = (0, 0);
        while one < self.ranges.len() && two < other.ranges.len() {
            let ((low_one, high_one), (low_two, high_two)) = (self.ranges[one], other.ranges[two]);
            if low_one.max(low_two) <= high_one.min(high_two) {
                return false;
            }
            if high_one < high_two { one += 1 } else { two += 1 }
        }
        true
    }

    pub fn is_subset_of(&self, other: &CharSet) -> bool {
        let mut two = 0;
        for (low, high) in &self.ranges {
            while two < other.ranges.len() && other.ranges[two].1 < *low {
                two += 1;
            }
            if two == other.ranges.len() || other.ranges[two].0 > *low || other.ranges[two].1 < *high {
                return false;
            }
        }
        true
    }

    /// The union of many sets at once.
    pub fn union_of<'s>(max: u32, sets: impl IntoIterator<Item = &'s CharSet>) -> CharSet {
        CharSet::of(max, sets.into_iter().flat_map(|set| set.ranges.iter().copied()))
    }

    /// The characters that at least two of the sets hold.
    pub fn covered_twice<'s>(max: u32, sets: impl IntoIterator<Item = &'s CharSet>) -> CharSet {
        let mut events: Vec<(u32, i32)> = Vec::new();
        for (low, high) in sets.into_iter().flat_map(|set| set.ranges.iter()) {
            events.push((*low, 1));
            events.push((high + 1, -1));
        }
        events.sort_unstable();
        let (mut ranges, mut depth, mut start) = (Vec::new(), 0, 0);
        for (at, step) in events {
            if depth >= 2 && depth + step < 2 && at > start {
                ranges.push((start, at - 1));
            }
            if depth < 2 && depth + step >= 2 {
                start = at;
            }
            depth += step;
        }
        CharSet::of(max, ranges)
    }

    pub fn is_superset_of(&self, other: &CharSet) -> bool {
        other.is_subset_of(self)
    }

    /// Whether every character of a range is in the set.
    pub fn contains_range(&self, (low, high): (u32, u32)) -> bool {
        self.ranges.iter().any(|(from, to)| *from <= low && high <= *to)
    }

    pub fn chars(&self) -> impl Iterator<Item = u32> + '_ {
        self.ranges.iter().flat_map(|(low, high)| *low..=*high)
    }
}

#[cfg(test)]
mod tests {
    use super::CharSet;

    #[test]
    fn ranges_merge_and_operate_as_refa_char_sets() {
        let set = CharSet::of(0xffff, [(5, 9), (1, 3), (4, 4), (20, 30)]);
        assert_eq!(set.ranges, vec![(1, 9), (20, 30)]);
        assert_eq!(set.size(), 20);
        assert_eq!(set.negate().ranges, vec![(0, 0), (10, 19), (31, 0xffff)]);
        let other = CharSet::of(0xffff, [(8, 22)]);
        assert_eq!(set.intersect(&other).ranges, vec![(8, 9), (20, 22)]);
        assert_eq!(set.without(&other).ranges, vec![(1, 7), (23, 30)]);
        assert!(CharSet::of(0xffff, [(2, 3)]).is_subset_of(&set));
        assert!(set.has(25) && !set.has(15));
        assert!(CharSet::all(0x10ffff).is_all());
        assert!(
            !CharSet::of(0xffff, [(2, 10)]).is_subset_of(&set)
                && set.is_disjoint_with(&CharSet::of(0xffff, [(10, 19)]))
        );
        let twice = CharSet::covered_twice(0xffff, [&set, &other, &CharSet::of(0xffff, [(9, 9)])]);
        assert_eq!(twice.ranges, vec![(8, 9), (20, 22)]);
    }
}
