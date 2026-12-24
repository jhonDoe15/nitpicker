//! Whether every request one Ant style pattern matches is also matched by another. Only whole `*`, `{name}` and a
//! trailing `**` segment are read as wildcards; a pattern with any other wildcard covers only itself.

fn segments(pattern: &str) -> Vec<&str> {
    pattern.split('/').filter(|segment| !segment.is_empty()).collect()
}

fn is_single_wildcard(segment: &str) -> bool {
    segment == "*"
        || (segment.starts_with('{') && segment.ends_with('}') && !segment.starts_with("{*") && !segment.contains(':'))
}

fn is_literal(segment: &str) -> bool {
    !segment.contains(['*', '?', '{', '}'])
}

pub fn covers(broad: &str, narrow: &str) -> bool {
    if broad == narrow {
        return true;
    }
    if !broad.starts_with('/') || !narrow.starts_with('/') {
        return false;
    }
    let same_ending = broad.ends_with('/') == narrow.ends_with('/');
    let (broad, narrow) = (segments(broad), segments(narrow));
    let open = broad.last() == Some(&"**");
    let fixed = &broad[..broad.len() - usize::from(open)];
    if narrow.len() < fixed.len() || (!open && (narrow.len() != fixed.len() || !same_ending)) {
        return false;
    }
    fixed.iter().zip(&narrow).all(|(wide, tight)| {
        if is_single_wildcard(wide) {
            *tight != "**" && !tight.starts_with("{*")
        } else {
            is_literal(wide) && wide == tight
        }
    })
}
