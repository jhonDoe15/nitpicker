use super::parse::Hunk;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

static WORDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{N}_$]+").expect("regex"));

const EDITED_LINE_SIMILARITY: f64 = 0.5;

struct Words {
    total: usize,
    counts: HashMap<String, usize>,
}

fn words(line: &str) -> Words {
    let mut found = Words {
        total: 0,
        counts: HashMap::new(),
    };
    for word in WORDS.find_iter(line) {
        found.total += 1;
        *found.counts.entry(word.as_str().to_string()).or_default() += 1;
    }
    found
}

fn similarity(before: &Words, after: &Words) -> f64 {
    let total = before.total + after.total;
    if total == 0 {
        return 1.0;
    }
    let shared: usize = after
        .counts
        .iter()
        .map(|(word, count)| (*count).min(before.counts.get(word).copied().unwrap_or(0)))
        .sum();
    (2 * shared) as f64 / total as f64
}

fn unpaired(removed: &[&String], added: &[&String]) -> Vec<usize> {
    let before: Vec<Words> = removed.iter().map(|line| words(line)).collect();
    let after: Vec<Words> = added.iter().map(|line| words(line)).collect();
    let mut candidates = Vec::new();
    for (added_index, words) in after.iter().enumerate() {
        for (removed_index, earlier) in before.iter().enumerate() {
            let score = similarity(earlier, words);
            if score >= EDITED_LINE_SIMILARITY {
                candidates.push((score, added_index, removed_index));
            }
        }
    }
    candidates.sort_by(|left, right| right.0.total_cmp(&left.0));
    let mut paired_added = vec![false; added.len()];
    let mut paired_removed = vec![false; removed.len()];
    for (_, one, other) in candidates {
        if !paired_added[one] && !paired_removed[other] {
            paired_added[one] = true;
            paired_removed[other] = true;
        }
    }
    (0..added.len()).filter(|index| !paired_added[*index]).collect()
}

pub fn inserted(hunks: &[Hunk]) -> Vec<usize> {
    let complete = || hunks.iter().filter(|hunk| hunk.complete);
    let added: Vec<(usize, &String)> = complete()
        .flat_map(|hunk| {
            hunk.head
                .lines
                .iter()
                .enumerate()
                .map(|(at, text)| (hunk.head.start + at, text))
        })
        .collect();
    let removed: Vec<&String> = complete().flat_map(|hunk| &hunk.base.lines).collect();
    let texts: Vec<&String> = added.iter().map(|(_, text)| *text).collect();
    let mut found: Vec<usize> = hunks
        .iter()
        .filter(|hunk| !hunk.complete)
        .flat_map(|hunk| hunk.head.start + hunk.base.count..hunk.head.start + hunk.head.count)
        .collect();
    found.extend(unpaired(&removed, &texts).into_iter().map(|index| added[index].0));
    found.sort_unstable();
    found
}
