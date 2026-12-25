//! Offsets that were boundaries once: the name, the string or the bytes hold something else where the offset is used.
//! Each of these functions can panic on text with `é`.
use super::reported;

fn silent<'f>(source: &'f str) -> Vec<&'f str> {
    let found = reported(source);
    let slices = source
        .lines()
        .filter(|line| line.contains("drop(&") || line.contains("..body.find"));
    slices.filter(|line| !found.contains(&line.trim())).collect()
}

const CHANGED: &str = r#"
struct P { text: String, at: usize }
impl P {
    fn field_moved(&mut self) { if self.text.as_bytes().get(self.at) == Some(&b'/') { self.at += 2; drop(&self.text[self.at..]); } }
    fn field_bumped(&mut self) { if self.text.as_bytes()[self.at] == b'/' { self.bump(); drop(&self.text[self.at..]); } }
    fn bump(&mut self) { self.at += 2; }
    fn exit(&mut self) {}
    fn soft_exit(&mut self, s: &str, n: usize) { if s.as_bytes()[n] != b'/' { self.exit(); } drop(&s[n + 1..]); }
}
struct Node { text: String }
fn other_node(node: &Node, next: &Node, k: usize) { if node.text.as_bytes()[k] == b'/' { let node = next; drop(&node.text[k + 1..]); } }
fn other_node_get(node: &Node, next: &Node, k: usize) { if node.text.as_bytes().get(k) == Some(&b'/') { let node = next; drop(&node.text[k + 1..]); } }
fn skip(a: &mut usize) { *a += 1; }
fn range_to(s: &str, n: usize) { if s.as_bytes().get(..n) == Some(b"ab") { drop(&s[n + 1..]); } }
fn by_mut(s: &str, k: usize) { let mut at = k; if s.as_bytes().get(at) == Some(&b'/') { skip(&mut at); drop(&s[at + 1..]); } }
fn chain(s: &str, o: &str, k: usize) { let at = k; if s.as_bytes().get(at) == Some(&b'/') && let Some(at) = o.find('x') { drop(&s[at + 1..]); } }
fn tup(s: &str, k: usize, o: u8) { let b = s.as_bytes(); match (b[k], o) { (_, b'/') => drop(&s[k + 1..]), _ => {} } }
fn stale_get(s: &str, k: usize) { let b = s.as_bytes(); let s = s.trim_start(); if b.get(k) == Some(&b'/') { drop(&s[k + 1..]); } }
fn stale_neg(s: &str, k: usize) { let b = s.as_bytes(); let s = s.trim_start(); if b[k] != b'/' { return; } drop(&s[k + 1..]); }
fn bytes_moved(s: &str, k: usize) { let mut b = s.as_bytes(); b = &b[1..]; if b.get(k) == Some(&b'/') { drop(&s[k + 1..]); } }
fn removed(mut s: String, k: usize) { if s.as_bytes()[k] != b'/' { return; } s.remove(0); drop(&s[k + 1..]); }
fn from_shadow(s: &str) { let from = 0; let Some(at) = s[from..].find('/') else { return }; let from = from + 1; let c = from + at; drop(&s[c + 1..]); }
fn from_late(s: &str) { let mut from = 0; let a = s[from..].find('/'); from += 1; let Some(at) = a else { return }; let c = from + at; drop(&s[c + 1..]); }
fn from_loop(s: &str) { let mut from = 0; let Some(at) = s[from..].find('/') else { return }; loop { let c = from + at; drop(&s[c + 1..]); from += 1; } }
fn from_mut(s: &str) { let mut from = 0; let Some(at) = s[from..].find('/') else { return }; skip(&mut from); let c = from + at; drop(&s[c + 1..]); }
fn from_rest(s: &str) { let mut from = 0; let rest = &s[from..]; from += 1; let Some(at) = rest.find('/') else { return }; let c = from + at; drop(&s[c + 1..]); }
fn text_shadow(s: &str) { let from = 0; let Some(at) = s[from..].find('/') else { return }; let s = s.trim_start(); let c = from + at; drop(&s[c + 1..]); }
fn text_shadow_opt(s: &str) { let a = s.find('/'); let s = s.trim_start(); if let Some(at) = a { drop(&s[at + 1..]); } }
fn text_assigned(mut s: &str) { let from = 0; let Some(at) = s[from..].find('/') else { return }; s = s.trim_start(); let c = from + at; drop(&s[c + 1..]); }
fn head_trim(s: &str) { let h = s[..5].trim_start(); let Some(at) = h.find('/') else { return }; drop(&s[at + 1..]); }
fn elem_shadow_neg(s: &str) { for (i, c) in s.char_indices() { let c = if c == 'é' { '/' } else { c }; if c != '/' { continue; } drop(&s[i + 1..]); } }
fn elem_shadow_pos(s: &str) { for (i, c) in s.char_indices() { let c = if c == 'é' { '/' } else { c }; if c == '/' { drop(&s[i + 1..]); } } }
fn elem_other(s: &str) { for (i, c) in s.char_indices() { for c in "/a".chars() { if c != '/' { continue; } drop(&s[i + 1..]); } } }
fn has_dot(p: &str) -> bool { p.ends_with('.') }
fn helper_pop(mut s: String) { if has_dot(&s) { s.pop(); drop(&s[..s.len() - 1]); } }
fn helper_closure(s: &str) { let has_dot = |p: &str| p.len() > 1; if has_dot(s) { drop(&s[..s.len() - 1]); } }
fn opt_changed(s: &str) { let mut a = s.find('/'); if let Some(x) = a.as_mut() { *x += 1; } let Some(at) = a else { return }; drop(&s[at + 1..]); }
fn each_place(s: &str) { let mut b = s.as_bytes(); b = &b[1..]; let a = (0..b.len()).find(|i| b[*i] == b'/').unwrap(); drop(&s[a + 1..]); }
fn fold(s: &str) { let m = s.match_indices('/'); m.fold(0, |n, (at, _)| { drop(&s[n + 1..]); at }); }

fn else_if(s: &str, k: usize, z: bool) { let b = s.as_bytes(); if z { drop(0); } else if b[k] != b'/' { return; } drop(&s[k + 1..]); }
fn free_exit(s: &str, k: usize) { let b = s.as_bytes(); if b[k] != b'/' { exit(k); } drop(&s[k + 1..]); }
fn or_let(s: &str, k: usize) { let b = s.as_bytes(); if b[k] != b'/' { return; } let (k, _) = (k + 1, 0); drop(&s[k + 1..]); }
fn assign_tuple(s: &str, k: usize) { let mut at = k; let b = s.as_bytes(); if b[at] != b'/' { return; } (at, _) = (at + 1, 0); drop(&s[at + 1..]); }
fn from_tuple(s: &str) { let mut from = 0; let Some(at) = s[from..].find('/') else { return }; (from, _) = (1, 0); let c = from + at; drop(&s[c + 1..]); }
fn b_split(text: &str, end: usize) { let Some((_, value)) = text[..end].split_once(':') else { return }; let Some(i) = value.find('/') else { return }; drop(&text[i + 1..]); }
fn c_trim(text: &str, end: usize) { let head = text[..end].trim_start(); let Some(i) = head.find('/') else { return }; drop(&text[i + 1..]); drop(&text[..i]); }
fn d_arm<'a>(text: &'a str, other: Option<&str>) -> &'a str { match other { Some(body) => &text[..body.find('/').unwrap() + 1], None => "", } }
fn e_rest(s: &str) { let mut from = 0; let rest = &s[from..]; from += 1; let Some(rel) = rest.find('/') else { return }; let close = from + rel; drop(&s[close + 1..]); }
fn f_two(s: &str) { let mut from = 0; let found = s[from..].find('/'); from += 1; let Some(rel) = found else { return }; let close = from + rel; drop(&s[close + 1..]); }
fn g_shadow(s: &str) { let from = 0; let Some(rel) = s[from..].find('/') else { return }; let from = s.len() / 2; let close = from + rel; drop(&s[close + 1..]); }
fn h_loop(s: &str) { let mut from = 0; let Some(rel) = s[from..].find('/') else { return }; loop { let close = from + rel; drop(&s[close + 1..]); from += 1; } }
fn i_getto(text: &str, end: usize) { let bytes = text.as_bytes(); let end = end * 2; if bytes.get(..end) == Some(b"//") { drop(&text[end + 1..]); } }
fn k_tuple(text: &str, quote: char) { for (at, c) in text.char_indices() { match (c, quote) { (_, '"') => drop(&text[at + 1..]), _ => {} } } }
fn k_rest(text: &str, quote: char, x: u8) { for (at, c) in text.char_indices() { match (x, c, quote) { (.., '"') => drop(&text[at + 1..]), _ => {} } } }
fn l_line(text: &str, node: Node) { let mut byte = node.start_byte(); byte += 1; drop(&text[byte - node.start_position().column..]); }
fn n_guard(text: &str, other: usize) { let end = match text.find('/') { Some(at) if other > at => other, _ => return }; drop(&text[end + 1..]); }
fn base_moved(text: &str, other: &str) { let Some(at) = text.find('/') else { return }; let text = other; drop(&text[at + 1..]); }
fn node_moved(text: &str, mut node: Node) { let byte = node.start_byte(); node = next(node); drop(&text[byte - node.start_position().column..]); }
fn inner_rest(text: &str) { let head = &text[..9][3..]; let Some(i) = head.find('/') else { return }; drop(&text[i + 1..]); }
fn moved_rest(text: &str, mut from: usize) { while let Some(rel) = text[from..].find('/') { from += 1; drop(&text[from + rel..]); } }
fn shadow_bytes(text: &str, other: &[u8], at: usize) { let at = at * 2; let bytes = text.as_bytes(); let bytes = other; if bytes[at] == b'/' { drop(&text[at + 1..]); } }
"#;

#[test]
fn a_proof_ends_where_the_value_changes() {
    assert_eq!(silent(CHANGED), [""; 0]);
}

const LEFT: &str = r#"
struct P { text: String }
fn by_closure(s: &str, k: usize) { let b = s.as_bytes(); let mut at = k; if b[at] != b'/' { return; } let mut f = |z: bool| { if z { at += 1; return; } }; f(true); drop(&s[at + 1..]); }
fn inner_break(s: &str, k: usize, z: bool) { let b = s.as_bytes(); let mut at = k; if b[at] != b'/' { return; } loop { at += 1; if z { break; } return; } drop(&s[at + 1..]); }
fn outer_label(s: &str, k: usize, z: bool) { let b = s.as_bytes(); let mut at = k; 'a: loop { if b[at] != b'/' { return; } loop { at += 1; if z { break; } continue 'a; } drop(&s[at + 1..]); } }
fn labelled(s: &str, k: usize, z: bool) { let b = s.as_bytes(); if b[k] != b'/' { 'x: { if z { break 'x; } return; } } drop(&s[k + 1..]); }
fn arm_guard(s: &str, k: usize, z: u8) { let b = s.as_bytes(); let mut at = k; if b[at] != b'/' { return; } match z { 0 if { at += 1; false } => {} _ => drop(&s[at + 1..]) } }
fn in_test(s: &str, k: usize) { let b = s.as_bytes(); let mut at = k; if b.get(at) == Some(&b'/') && skip(&mut at) && at < s.len() { drop(&s[at + 1..]); } }
fn letter(s: &str) { for (i, mut c) in s.char_indices() { if c == 'é' { c = '/'; } if c != '/' { continue; } drop(&s[i + 1..]); } }
fn place(s: &str) { for (mut i, c) in s.char_indices() { i += 1; if c != '/' { continue; } drop(&s[i + 1..]); } }
fn other_text(s: &str) { let r = s.split_once(':').map_or(s, |(_, s)| s); let Some(at) = r.find('/') else { return }; drop(&s[at + 1..]); }
fn early_else(s: &str, z: bool) { let a = s.find('/').or_else(|| { if z { return Some(3); } s.find('a') }); let Some(at) = a else { return }; drop(&s[at + 1..]); }
fn early_then(s: &str, z: bool) { let a = s.find('/').and_then(|a| { if z { return Some(a + 2); } s.find('a') }); let Some(at) = a else { return }; drop(&s[at + 1..]); }
fn aborts(s: &str, k: usize) { if s.as_bytes()[k] != b'/' { tx::abort(); } drop(&s[k + 1..]); }
fn given_exit(s: &str, k: usize, exit: impl Fn(i32)) { if s.as_bytes()[k] != b'/' { exit(1); } drop(&s[k + 1..]); }
fn chopped(s: &mut String, k: usize) { if s.as_bytes()[k] != b'/' { return; } chop(s); drop(&s[k + 1..]); }
fn split(mut s: String, k: usize) { if s.as_bytes()[k] != b'/' { return; } s = s.split_off(1); drop(&s[k + 1..]); }
fn of_owner(p: &mut P, k: usize) { if p.text.as_bytes()[k] != b'/' { return; } p.cut(); drop(&p.text[k + 1..]); }
fn replaced(s: &str) { let mut a = s.find('/'); a.replace(3); let Some(at) = a else { return }; drop(&s[at + 1..]); }
fn by_ref(s: &str) { let mut a = s.find('/'); if let Some(ref mut x) = a { *x += 1; } let Some(at) = a else { return }; drop(&s[at + 1..]); }
fn has_dot(s: &str) -> bool { s.ends_with('.') }
fn grown(mut s: String) { if has_dot(&s) { s.push('é'); drop(&s[..s.len() - 1]); } }
impl P { fn aborted(&mut self, k: usize) { if self.text.as_bytes()[k] != b'/' { self.abort(); } drop(&self.text[k + 1..]); } }
"#;

#[test]
fn a_change_counts_unless_the_code_surely_leaves_after_it() {
    assert_eq!(silent(LEFT), [""; 0]);
}

#[test]
fn reading_or_growing_the_text_moves_nothing() {
    let source = r#"
struct P { text: String }
impl P {
    fn log(&self) {}
    fn after(&mut self) { let Some(at) = self.text.find('/') else { return }; self.log(); drop(&self.text[at + 1..]); }
    fn tested(&mut self, k: usize) { if self.text.as_bytes()[k] == b'/' { self.log(); drop(&self.text[k + 1..]); } }
}
fn grown(mut s: String) { let i = s.find('/').unwrap(); s.push('x'); drop(&s[i + 1..]); }
fn exits(s: &str, k: usize) { if s.as_bytes()[k] != b'/' { std::process::exit(1); } drop(&s[k + 1..]); }
fn chained(s: &str, b: Option<usize>) { let bytes = s.as_bytes(); if let Some(at) = b && bytes[at] == b'/' { drop(&s[at + 1..]); } }
"#;
    assert_eq!(reported(source), [""; 0]);
}
