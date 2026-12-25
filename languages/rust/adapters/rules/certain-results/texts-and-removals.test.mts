import { describe, expect, it } from 'vitest';
import { engine, engineRuleFindings } from '../test-support/engine-report.mts';
import { isMarked, markedLines } from './test-support/marked-lines.mts';

const INTO_STRINGS = [
  'fn told(n: u32) -> String {\n    let mut out = String::new();\n    write!(out, "{n}").unwrap();\n    out\n}',
  'fn told(out: &mut String) { writeln!(out, "a").expect("a string takes all text"); }',
  'fn told(out: &mut String) { std::writeln!(&mut *out, "a").unwrap(); }',
  'fn told(n: u32) -> String {\n    let mut out = n.to_string();\n    write!(&mut out, "a").unwrap();\n    out\n}',
  'fn told() {\n    let mut out = "a".to_owned();\n    write!(out, "a").unwrap();\n}',
  'struct Page { text: String }\nimpl Page {\n    fn told(&mut self) { write!(self.text, "a").unwrap(); }\n}',
];

const ELSEWHERE = [
  'fn told(file: &mut std::fs::File) { std::io::Write::write_fmt(file, format_args!("a")).unwrap(); }',
  'fn told(mut file: std::fs::File) { writeln!(file, "a").unwrap(); }',
  'fn told(socket: &mut std::net::TcpStream) { write!(socket, "a").unwrap(); }',
  'fn told<W: std::io::Write>(out: &mut W) { write!(out, "a").unwrap(); }',
  'fn told(out: &mut std::fmt::Formatter<\'_>) { write!(out, "a").unwrap(); }',
  'fn told(out: &mut Vec<u8>) { write!(out, "a").unwrap(); }',
  'macro_rules! write { ($($all:tt)*) => { Err::<(), ()>(()) }; }\nfn told(out: &mut String) { write!(out, "a").unwrap(); }',
  'fn told(given: &[u8]) {\n    let mut out = given.to_owned();\n    write!(out, "a").unwrap();\n}',
  'fn told(lock: &std::sync::Mutex<u32>) { *lock.lock().unwrap() += 1; }',
  'fn told(out: &mut String, n: &str) { write!(out, "{}", n.parse::<u32>().unwrap()).ok(); }',
];

const TESTS = `use std::{env, fs, process::Command};

#[test]
fn saves() {
    let dir = env::temp_dir().join("shop");
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::write(&dir, "a");
    let _ = Command::new("git").status();
    let _ = std::fs::remove_file(&dir);
    let _ = fs::remove_file(&dir).or_else(|_| fs::write(&dir, "a"));
    let _ = fs::remove_file(&dir).map(|()| fs::write(&dir, "a"));
    let kept = fs::remove_dir(&dir);
    fs::remove_file(&dir).unwrap();
}
`;

describe.skipIf(engine === undefined)('a result with no failure to answer', () => {
  it.each(INTO_STRINGS)('is that of writing into a String: %s', (code) => {
    expect(isMarked(code)).toBe(true);
  });

  it.each(ELSEWHERE)('is not that of another call: %s', (code) => {
    expect(isMarked(code)).toBe(false);
  });

  it('has the place clippy gives it, in characters, behind other letters and tabs', () => {
    const code = `fn told(out: &mut String) {\n\tlet _face = "\u{1F600}é"; write!(out, "a").unwrap();\n}`;
    const [mark] = engineRuleFindings({ 'src/lib.rs': `use std::fmt::Write;\n${code}\n` }).filter(
      ({ rule }) => rule === '_CertainResult',
    );

    expect(mark?.location).toEqual({ line: 3, column: 20 });
  });

  it('is that of a scratch file removed in a test, and of nothing else dropped there', () => {
    const removed = ['let _ = fs::remove_dir_all(&dir);', 'let _ = std::fs::remove_file(&dir);'];

    expect(markedLines({ 'src/lib.rs': '', 'tests/saving.rs': TESTS })).toEqual(removed);
    expect(markedLines({ 'src/lib.rs': `#[cfg(test)]\nmod tests {\n${TESTS}}\n` })).toEqual(
      removed,
    );
  });
});
