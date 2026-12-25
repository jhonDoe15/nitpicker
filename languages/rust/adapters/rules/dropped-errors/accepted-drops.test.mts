import { describe, expect, it } from 'vitest';
import { engine } from '../test-support/engine-report.mts';
import { droppedLines, inSave } from './test-support/dropped-errors.mts';

describe.skipIf(engine === undefined)('an error that somebody learns of', () => {
  it.each([
    [
      'ends the program',
      'if let Err(error) = fs::write(path, text) {\n        panic!("{error}");\n    }',
    ],
    [
      'is logged',
      'if let Err(error) = fs::write(path, text) {\n        tracing::warn!(%error, "not saved");\n    }',
    ],
    [
      'is logged without its text',
      'if fs::write(path, text).is_err() {\n        tracing::warn!("not saved");\n    }',
    ],
    [
      'is logged on the way to ok()',
      'fs::write(path, text).inspect_err(|error| tracing::warn!("{error}")).ok();',
    ],
    [
      'is logged while it is turned',
      'let _ = fs::write(path, text).map_err(|error| tracing::warn!("{error}"));',
    ],
    [
      'is logged in place of a value',
      'fs::write(path, text).unwrap_or_else(|error| tracing::warn!("{error}"));',
    ],
  ])('is left alone when it %s', (_, statement) => {
    expect(droppedLines(inSave(statement))).toEqual([]);
  });

  it.each([
    ['a yes or no', 'pub fn save(path: &Path) -> bool {\n    fs::write(path, "x").is_ok()\n}\n'],
    ['an Option', 'pub fn save(path: &Path) -> Option<()> {\n    fs::write(path, "x").ok()\n}\n'],
    [
      'a match value',
      'pub fn save(path: &Path) -> bool {\n    match fs::write(path, "x") {\n        Ok(()) => true,\n        Err(_) => false,\n    }\n}\n',
    ],
    [
      'a counter',
      'pub fn save(paths: &[&Path]) -> usize {\n    let mut failed = 0;\n    for path in paths {\n        if fs::write(path, "x").is_err() {\n            failed += 1;\n        }\n    }\n    failed\n}\n',
    ],
    [
      'another way to do it',
      'pub fn save(path: &Path, spare: &Path) -> io::Result<()> {\n    fs::write(path, "x").or_else(|_| fs::write(spare, "x"))\n}\n',
    ],
    [
      'a name that is read later',
      'pub fn save(path: &Path) -> io::Result<()> {\n    let saved = fs::write(path, "x");\n    saved\n}\n',
    ],
  ])('is left alone when the caller gets %s', (_, code) => {
    expect(droppedLines(code)).toEqual([]);
  });

  it('is left alone when a task logs it, or somebody keeps the task', () => {
    const code =
      'pub async fn store(path: &Path) -> io::Result<()> {\n    tokio::fs::write(path, "x").await\n}\n\npub async fn all(path: &\'static Path) {\n    tokio::spawn(async move {\n        if let Err(error) = store(path).await {\n            tracing::warn!("{error}");\n        }\n    });\n    let task = tokio::spawn(store(path));\n    if let Ok(Err(error)) = task.await {\n        tracing::warn!("{error}");\n    }\n}\n';

    expect(droppedLines(code)).toEqual([]);
  });
});

describe.skipIf(engine === undefined)('an error that tells nothing', () => {
  it.each([
    [
      'the expected error is named',
      'pub fn save(path: &Path) -> io::Result<()> {\n    match fs::hard_link(path, "b") {\n        Ok(()) => {}\n        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}\n        Err(error) => return Err(error),\n    }\n    Ok(())\n}\n',
    ],
    [
      'text is written to a String',
      'use std::fmt::Write;\n\npub fn label(value: u32) -> String {\n    let mut text = String::new();\n    let _ = write!(text, "{value}");\n    writeln!(text, "{value}").ok();\n    text\n}\n',
    ],
    [
      'text is written to a String that is passed in',
      'use std::fmt::Write;\n\npub fn label(text: &mut String, value: u32) {\n    let _ = write!(text, "{value}");\n}\n',
    ],
    [
      'the receiver of a channel is gone',
      'use std::sync::mpsc::Sender;\n\npub fn announce(listeners: &Sender<u32>, value: u32) {\n    let _ = listeners.send(value);\n    listeners.send(value).ok();\n}\n',
    ],
    [
      'the terminal is closed',
      'use std::io::Write;\n\npub fn show(text: &str) {\n    let _ = writeln!(io::stderr(), "{text}");\n    let _ = io::stdout().flush();\n}\n',
    ],
    [
      'a value is only read or parsed',
      'pub fn port(text: &str) -> Option<u16> {\n    let _ = text.parse::<u8>();\n    text.parse().ok()\n}\n',
    ],
  ])('is left alone when %s', (_, code) => {
    expect(droppedLines(code)).toEqual([]);
  });

  it('is left alone in Drop, which cannot return it', () => {
    const code =
      'pub struct Index<\'a> {\n    path: &\'a Path,\n}\n\nimpl Drop for Index<\'_> {\n    fn drop(&mut self) {\n        let _ = fs::write(self.path, "closed");\n        fs::rename(self.path, "last").ok();\n    }\n}\n';

    expect(droppedLines(code)).toEqual([]);
  });

  it('is left alone when another failure is already on its way out', () => {
    const code =
      'pub fn save(path: &Path, spare: &Path) -> io::Result<()> {\n    if let Err(error) = fs::write(path, "x") {\n        let _ = fs::copy(spare, path);\n        return Err(error);\n    }\n    Ok(())\n}\n';

    expect(droppedLines(code)).toEqual([]);
  });

  it.each([
    'let _ = fs::remove_file(path);',
    'fs::remove_dir_all(path).ok();',
    'let _ = fs::create_dir_all(path);',
  ])('is left alone when the file may be gone or there already: %s', (statement) => {
    expect(droppedLines(inSave(statement))).toEqual([]);
  });
});

describe.skipIf(engine === undefined)('what the rule cannot judge', () => {
  it.each([
    ['a call of a library it does not know', inSave('let _ = shop_client::upload(path, text);')],
    [
      'a method on a value of unknown type',
      'pub fn save(store: &impl Sink, text: &str) {\n    let _ = store.save(text);\n}\n',
    ],
    [
      'a function of the project that returns no Result',
      'fn keep(path: &Path) -> Option<u64> {\n    path.metadata().ok().map(|found| found.len())\n}\n\npub fn close(path: &Path) {\n    let _ = keep(path);\n}\n',
    ],
    [
      'a function with the name of a std one',
      'pub mod shop {\n    mod fs {\n        pub fn write(_: &str) -> usize {\n            1\n        }\n    }\n\n    pub fn close() {\n        let _ = fs::write("x");\n    }\n}\n',
    ],
  ])('is left alone: %s', (_, code) => {
    expect(droppedLines(code)).toEqual([]);
  });

  it('is left alone in tests', () => {
    const code =
      '#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn saves() {\n        fs::write("a", "x").ok();\n        assert!(Path::new("a").exists());\n    }\n}\n';

    expect(droppedLines(code)).toEqual([]);
  });
});
