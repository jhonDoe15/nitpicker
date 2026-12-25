use super::byte_slice::UncheckedByteSlice;
use super::pools::{IgnoredGlobalInit, SkippedPoolSettings};
use crate::rust::rules::{lines, messages, places};

const SLICES: &str = r#"
struct Cursor { text: String, at: usize }
fn after_prefix(line: &str, start: usize) -> &str {
    &line[start..]
}
fn before(text: &str, i: usize) -> &str {
    let at = text.find(':').unwrap_or(0);
    &text[..at - 1]
}
fn word(text: &str, other: &str) -> &str {
    let end = other.find(' ').unwrap_or(0);
    &text[..end]
}
impl Cursor {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }
}
fn fine(text: &str, name: &str) -> &str {
    let at = text.find("::").unwrap_or(0);
    let tail = &text[at + 2..];
    let colon = text.find(':').map_or(0, |i| i + 1);
    let found = text.find(name).map(|i| &text[i + name.len()..]);
    let short = if text.ends_with(".rs") { &text[..text.len() - 3] } else { text };
    for (i, _) in text.char_indices() {
        let _ = &text[..i];
    }
    &text[colon..]
}
fn guarded(text: &str, i: usize) -> &str {
    if text.is_char_boundary(i) { &text[i..] } else { text }
}
fn numbers(values: &[u8], i: usize) -> &[u8] {
    &values[i - 1..]
}
fn plus(text: &str) -> &str {
    let at = text.find(':').unwrap_or(0);
    &text[at + 2..]
}
#[cfg(test)]
mod tests {
    fn cut(text: &str, i: usize) -> &str { &text[i..] }
}
"#;

#[test]
fn slices_at_offsets_not_known_to_be_char_boundaries_are_reported() {
    assert_eq!(lines(&UncheckedByteSlice, "src/a.rs", SLICES), [4, 8, 12, 16, 38]);
    let found = messages(&UncheckedByteSlice, SLICES);
    assert!(found[0].contains("an offset passed in"), "{}", found[0]);
    assert!(found[1].contains("an offset minus a count"), "{}", found[1]);
    assert!(found[2].contains("from a different string"), "{}", found[2]);
    assert!(found[3].contains("stored in a field"), "{}", found[3]);
    assert!(found[4].contains("plus a count"), "{}", found[4]);
}

const POOLS: &str = r#"
fn local(items: &[u32]) -> u32 {
    let pool = rayon::ThreadPoolBuilder::new().stack_size(64 << 20).build().expect("pool");
    let wrong: u32 = items.par_iter().map(|item| deep(*item)).sum();
    let right: u32 = pool.install(|| items.par_iter().map(|item| deep(*item)).sum());
    wrong + right
}
fn global(items: &[u32]) {
    items.par_iter().for_each(|item| deep(*item));
    rayon::ThreadPoolBuilder::new().num_threads(4).build_global().expect("pool");
    items.par_iter().for_each(|item| deep(*item));
}
fn plain(items: &[u32]) {
    let pool = rayon::ThreadPoolBuilder::new().build().expect("pool");
    items.par_iter().for_each(|item| deep(*item));
}
fn lazy(items: &[u32]) {
    let pool = || rayon::ThreadPoolBuilder::new().num_threads(2).stack_size(1 << 20).build().ok();
    pool().map(|pool| pool.install(|| items.par_iter().count()));
    rayon::join(|| 1, || 2);
}
"#;

#[test]
fn parallel_work_outside_the_configured_pool_is_reported() {
    assert_eq!(lines(&SkippedPoolSettings, "src/a.rs", POOLS), [4, 9, 20]);
    let found = messages(&SkippedPoolSettings, POOLS);
    assert!(found[0].contains("`stack_size` does not apply"), "{}", found[0]);
    assert!(found[1].contains("`num_threads` never applies"), "{}", found[1]);
    assert!(found[2].contains("`stack_size` and `num_threads`"), "{}", found[2]);
}

const INITS: &str = r#"
fn start() {
    let _ = rayon::ThreadPoolBuilder::new().stack_size(1 << 26).build_global();
    rayon::ThreadPoolBuilder::new().num_threads(2).build_global().ok();
    log::set_logger(&LOGGER).unwrap_or(());
    let _ = tracing::subscriber::set_global_default(subscriber).ok();
    drop(env_logger::try_init());
    rayon::ThreadPoolBuilder::new().build_global().map_err(|problem| problem.to_string())?;
    if let Err(problem) = log::set_logger(&LOGGER) { eprintln!("{problem}"); }
    let _ = SLOW.set(slow);
}
#[test]
fn logs() {
    let _ = env_logger::try_init();
}
"#;

#[test]
fn dropped_results_of_one_shot_initialisers_are_reported() {
    assert_eq!(lines(&IgnoredGlobalInit, "src/a.rs", INITS), [3, 4, 5, 6, 7]);
    assert!(messages(&IgnoredGlobalInit, INITS)[1].contains("`.ok()` drops that error"));
    assert!(lines(&IgnoredGlobalInit, "src/start_test.rs", INITS).is_empty());
}

const IN_MACROS: &str = r#"
fn cut(line: &str, start: usize) {
    println!("{}", &line[start..]);
    println!("{}", format!("{}", &line[..start - 1]));
}
fn local(items: &[u32]) {
    let pool = rayon::ThreadPoolBuilder::new().stack_size(1 << 20).build().unwrap();
    assert_eq!(items.par_iter().count(), 3);
}
fn start() {
    println!("{:?}", drop(env_logger::try_init()));
}
"#;

#[test]
fn findings_inside_macro_arguments_point_at_their_place_in_the_file() {
    assert_eq!(places(&UncheckedByteSlice, IN_MACROS), [(3, 21), (4, 35)]);
    assert_eq!(places(&SkippedPoolSettings, IN_MACROS), [(8, 16)]);
    assert_eq!(places(&IgnoredGlobalInit, IN_MACROS), [(11, 27)]);
}

const BOUNDARIES: &str = r#"
fn filtered(text: &str) {
    for (at, _) in text.char_indices().filter(|(_, c)| matches!(c, '<' | ',')) {
        let _ = &text[at + 1..];
    }
}
fn array(text: &str) -> &str {
    match text.find(['e', 'E']) {
        Some(at) => &text[at + 1..],
        None => text,
    }
}
fn compared(to: &str, index: usize) -> &str {
    let bytes = to.as_bytes();
    if bytes[1 + index] == b'/' { &to[2 + index..] } else { to }
}
fn shadowed(to: &str, index: usize) -> &[u8] {
    let (to, other) = (to.as_bytes(), 1);
    &to[2 + index..]
}
fn searched(path: &str, index: usize) -> &str {
    let bytes = path.as_bytes();
    let end = bytes.iter().skip(index + 1).position(|byte| *byte == b'/').map_or(bytes.len(), |found| found + index + 1);
    &path[..end]
}
fn whole(path: &str) -> &str {
    let end = path.bytes().position(|byte| byte == b'/').unwrap_or(0);
    &path[end + 1..]
}
fn inside(body: &str) {
    let from = body.find('(').unwrap_or(0);
    for (at, c) in body[from..].char_indices() {
        let _ = body.get(from..).map(|_| &body[..from + at]);
    }
}
fn resumed(text: &str) -> Option<&str> {
    let rest = text.find(':').unwrap_or(0);
    let open = text[rest..].find('{').map(|at| rest + at)?;
    Some(&text[open + 1..])
}
fn quoted(text: &str) {
    let at = text.find([',', ';']).unwrap_or(0);
    let _ = &text[at + 1..];
    for (at, _) in text.char_indices().filter(|(_, c)| matches!(c, '|' | ':')) {
        let _ = &text[at + 1..];
    }
}
fn diverging(text: &str) -> Option<&str> {
    let at = match text.find(':') { Some(at) => at, None => return None };
    let end = text.find('x').map_or(text.len(), |i| i);
    Some(&text[at + 1..end])
}
fn looped(text: &str) {
    for (at, c) in text.char_indices() {
        if c == '.' {
            let _ = &text[at + 1..];
        }
        match c {
            '(' | ')' => drop(&text[at + 1..]),
            _ => {}
        }
    }
    for (at, byte) in text.bytes().enumerate() {
        if byte == b':' && at > 0 {
            let _ = &text[at + 1..];
        }
    }
}
fn accent(text: &str) -> &str {
    let at = text.find('é').unwrap_or(0);
    &text[at + 1..]
}
fn unrelated(text: &str, other: &str) -> &str {
    let at = other.len();
    &text[at + 1..]
}
fn unfiltered(text: &str) {
    for (at, c) in text.char_indices() {
        if c == 'é' || c == '.' {
            let _ = &text[at + 1..];
        }
    }
}
fn too_far(text: &str) -> &str {
    let at = text.find(':').unwrap_or(0);
    &text[at + 2..]
}
fn moved(text: &str) -> &str {
    let at = text.find(':').map_or(0, |i| i + 1);
    &text[at + 1..]
}
fn relative(path: &str, index: usize) -> &str {
    let end = path.bytes().skip(index).position(|byte| byte == b'/').unwrap_or(0);
    &path[end + 1..]
}
"#;

#[test]
fn offsets_anchored_on_an_ascii_match_are_boundaries() {
    let reported: Vec<&str> = lines(&UncheckedByteSlice, "src/a.rs", BOUNDARIES)
        .into_iter()
        .map(|line| BOUNDARIES.lines().nth(line - 1).unwrap_or_default().trim())
        .collect();
    assert_eq!(
        reported,
        [
            "&text[at + 1..]",
            "&text[at + 1..]",
            "let _ = &text[at + 1..];",
            "&text[at + 2..]",
            "&text[at + 1..]",
            "&path[end + 1..]",
        ]
    );
}

const UNSOUND: &str = r#"
fn skipped(text: &str) {
    for (at, b) in text.bytes().skip(3).enumerate() {
        if b == b':' { drop(&text[at + 1..]); }
    }
}
fn fallback(text: &str, other: &str) {
    let at = text.find(':').unwrap_or(other.len());
    drop(&text[at + 1..]);
}
fn fallback_arm(text: &str) {
    let at = match text.find(':') { Some(i) => i, None => 1 };
    drop(&text[at + 1..]);
}
fn mapped(text: &str) {
    let at = text.char_indices().map(|(i, c)| (i + 1, c)).find(|(_, c)| *c == 'a').map_or(0, |(i, _)| i);
    drop(&text[at + 1..]);
}
fn counted(body: &str) {
    let from = body.find('(').unwrap_or(0);
    let n = body[from..].char_indices().count();
    drop(body.get(from..)); drop(&body[..from + n]);
}
fn advanced(text: &str) {
    for (mut at, c) in text.char_indices() {
        if c == '.' { at += 2; drop(&text[at + 1..]); }
    }
}
fn bumped(text: &str) {
    let mut at = text.find(':').unwrap_or(0);
    at += 1;
    drop(&text[at + 1..]);
}
fn shadowed(text: &str, n: usize) {
    { let text = text.as_bytes(); drop(text); }
    drop(&text[..n + 1]);
}
"#;

#[test]
fn offsets_that_can_fall_inside_a_character_stay_reported() {
    assert_eq!(
        lines(&UncheckedByteSlice, "src/a.rs", UNSOUND),
        [4, 9, 13, 17, 22, 26, 32, 36]
    );
}
