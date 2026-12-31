//! Myers' alignment of two token sequences, as `shared/source-text/token-alignment.mts` computes it.
mod lines;

pub type Pair = (usize, usize);

fn start_of_step(frontier: &[isize], offset: isize, diagonal: isize, edits: isize) -> (isize, isize) {
    let reached = |diagonal: isize| frontier[(diagonal + offset) as usize];
    if diagonal == -edits || (diagonal != edits && reached(diagonal - 1) < reached(diagonal + 1)) {
        (diagonal + 1, reached(diagonal + 1))
    } else {
        (diagonal - 1, reached(diagonal - 1) + 1)
    }
}

pub fn tokens<T: PartialEq>(left: &[T], right: &[T], max_edits: usize) -> Option<Vec<Pair>> {
    let limit = (left.len() + right.len()).min(max_edits) as isize;
    let offset = limit + 1;
    let mut frontier = vec![0isize; (2 * offset + 1) as usize];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    let (width, height) = (left.len() as isize, right.len() as isize);
    for edits in 0..=limit {
        let low = (offset - edits - 1) as usize;
        let high = (offset + edits + 1) as usize;
        trace.push(frontier[low..=high].to_vec());
        for diagonal in (-edits..=edits).step_by(2) {
            let (_, mut x) = start_of_step(&frontier, offset, diagonal, edits);
            let mut y = x - diagonal;
            while x < width && y < height && left[x as usize] == right[y as usize] {
                x += 1;
                y += 1;
            }
            frontier[(diagonal + offset) as usize] = x;
            if x >= width && y >= height {
                return Some(backtrack(&trace, (width, height)));
            }
        }
    }
    None
}

fn backtrack(trace: &[Vec<isize>], end: (isize, isize)) -> Vec<Pair> {
    let mut pairs = Vec::new();
    let (mut x, mut y) = end;
    for (edits, frontier) in trace.iter().enumerate().rev() {
        let edits = edits as isize;
        let offset = edits + 1;
        let (previous, _) = start_of_step(frontier, offset, x - y, edits);
        let previous_x = if edits == 0 {
            0
        } else {
            frontier[(previous + offset) as usize]
        };
        let previous_y = if edits == 0 { 0 } else { previous_x - previous };
        while x > previous_x && y > previous_y {
            x -= 1;
            y -= 1;
            pairs.push((x as usize, y as usize));
        }
        (x, y) = (previous_x, previous_y);
    }
    pairs.reverse();
    pairs
}

fn texts<'a>(side: &[(&'a str, usize)]) -> Vec<&'a str> {
    side.iter().map(|token| token.0).collect()
}

pub fn sequences(left: &[(&str, usize)], right: &[(&str, usize)], max_edits: usize) -> Option<Vec<Pair>> {
    let shorter = left.len().min(right.len());
    let prefix = left
        .iter()
        .zip(right)
        .take_while(|(one, other)| one.0 == other.0)
        .count();
    let ends = left.iter().rev().zip(right.iter().rev()).take(shorter - prefix);
    let suffix = ends.take_while(|(one, other)| one.0 == other.0).count();
    let middle_left = &left[prefix..left.len() - suffix];
    let middle_right = &right[prefix..right.len() - suffix];
    let inner = tokens(&texts(middle_left), &texts(middle_right), max_edits)
        .or_else(|| lines::aligned(middle_left, middle_right, max_edits))?;
    let mut pairs: Vec<Pair> = (0..prefix).map(|index| (index, index)).collect();
    pairs.extend(inner.into_iter().map(|(one, other)| (prefix + one, prefix + other)));
    pairs.extend((0..suffix).map(|at| (left.len() - suffix + at, right.len() - suffix + at)));
    Some(pairs)
}

#[cfg(test)]
mod tests {
    use super::{sequences, tokens};

    #[test]
    fn a_dropped_token_leaves_the_others_paired() {
        assert_eq!(tokens(&["a", "b", "c"], &["a", "c"], 10), Some(vec![(0, 0), (2, 1)]));
        assert_eq!(tokens(&["a"], &["b"], 1), None);
    }

    #[test]
    fn past_the_edit_limit_equal_lines_are_paired_first() {
        let left = [("a", 1), ("x", 2), ("y", 2), ("b", 3)];
        let right = [("p", 1), ("x", 2), ("y", 2), ("q", 3)];
        assert_eq!(sequences(&left, &right, 4), Some(vec![(1, 1), (2, 2)]));
    }
}
