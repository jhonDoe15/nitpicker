//! `getSuggestion`: the words of a dictionary within two edits of a word, closest first, with the optimal string
//! alignment distance of damerau-levenshtein 1.0.8 (BSD-2-Clause) over UTF-16 units, case ignored.

fn distance(word: &[u16], other: &[u16]) -> usize {
    if word.is_empty() || other.is_empty() {
        return word.len().max(other.len());
    }
    let mut matrix = vec![vec![0usize; other.len() + 1]; word.len() + 1];
    for (row, cells) in matrix.iter_mut().enumerate() {
        cells[0] = row;
    }
    for (column, cell) in matrix[0].iter_mut().enumerate() {
        *cell = column;
    }
    for row in 1..=word.len() {
        for column in 1..=other.len() {
            let cost = usize::from(word[row - 1] != other[column - 1]);
            let best = (matrix[row - 1][column] + 1)
                .min(matrix[row][column - 1] + 1)
                .min(matrix[row - 1][column - 1] + cost);
            let swapped =
                row > 1 && column > 1 && word[row - 1] == other[column - 2] && word[row - 2] == other[column - 1];
            matrix[row][column] = if swapped {
                best.min(matrix[row - 2][column - 2] + cost)
            } else {
                best
            };
        }
    }
    matrix[word.len()][other.len()]
}

/// The (at most two) dictionary words two edits or fewer from `word`.
pub fn suggestions<'d>(word: &str, dictionary: impl Iterator<Item = &'d str>) -> Vec<&'d str> {
    let units: Vec<u16> = word.to_uppercase().encode_utf16().collect();
    let mut close: Vec<(usize, &str)> = dictionary
        .map(|candidate| {
            (
                distance(&units, &candidate.to_uppercase().encode_utf16().collect::<Vec<_>>()),
                candidate,
            )
        })
        .filter(|(steps, _)| *steps <= 2)
        .collect();
    close.sort_by_key(|(steps, _)| *steps);
    close.into_iter().take(2).map(|(_, candidate)| candidate).collect()
}
