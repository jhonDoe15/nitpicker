import { describe, expect, it } from 'vitest';
import { engine } from '../test-support/engine-report.mts';
import { isMarked, markedLines } from './test-support/marked-lines.mts';

const INTO_STRINGS = [
  'fn told(n: u32) -> String {\n    let mut out = String::new();\n    write!(out, "{n}").unwrap();\n    out\n}',
  'fn told(out: &mut String) { writeln!(out, "a").expect("a string takes all text"); }',
  'fn told(out: &mut String) { std::writeln!(&mut *out, "a").unwrap(); }',
  'struct Page { text: String }\nimpl Page {\n    fn told(&mut self) { write!(self.text, "a").unwrap(); }\n}',
];

const ELSEWHERE = [
  'fn told(file: &mut std::fs::File) { std::io::Write::write_fmt(file, format_args!("a")).unwrap(); }',
  'fn told(mut file: std::fs::File) { writeln!(file, "a").unwrap(); }',
  'fn told(socket: &mut std::net::TcpStream) { write!(socket, "a").unwrap(); }',
  'fn told<W: std::io::Write>(out: &mut W) { write!(out, "a").unwrap(); }',
  'fn told(out: &mut std::fmt::Formatter<\'_>) { write!(out, "a").unwrap(); }',
  'fn told(out: &mut Vec<u8>) { write!(out, "a").unwrap(); }',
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

  it('is that of a scratch file removed in a test, and of nothing else dropped there', () => {
    const removed = ['let _ = fs::remove_dir_all(&dir);', 'let _ = std::fs::remove_file(&dir);'];

    expect(markedLines({ 'src/lib.rs': '', 'tests/saving.rs': TESTS })).toEqual(removed);
    expect(markedLines({ 'src/lib.rs': `#[cfg(test)]\nmod tests {\n${TESTS}}\n` })).toEqual(
      removed,
    );
  });
});
