import { describe, expect, it } from 'vitest';
import { engine } from '../test-support/engine-report.mts';
import { droppedErrors, droppedLines, inSave } from './test-support/dropped-errors.mts';

const STORE =
  'pub struct Store {\n    pub rows: Vec<String>,\n}\n\nimpl Store {\n    pub fn save(&self, path: &Path) -> io::Result<()> {\n        fs::write(path, self.rows.join(","))\n    }\n}\n\n';
const ASYNC_STORE =
  'pub async fn store(path: &Path) -> io::Result<()> {\n    tokio::fs::write(path, "x").await\n}\n\n';

describe.skipIf(engine === undefined)('an error that nobody reads', () => {
  it('is reported where the statement starts, with what to do', () => {
    expect(droppedErrors(inSave('fs::write(path, text).ok();'))).toEqual([
      {
        tool: 'rust-rules',
        rule: 'no-silent-error-drop',
        path: 'src/lib.rs',
        identity: '1dcce94cb410f5c11bbd2214:occurrence:1',
        location: { line: 4, column: 5 },
        classification: 'descriptive',
        message:
          '`fs::write` can fail, and its error is dropped here, so nobody learns of it. Return it with `?`, or log it. If the code is right as it is, add an exception with a reason to nitpicker.config.json.',
      },
    ]);
  });

  it.each([
    ['let _', 'let _ = fs::write(path, text);'],
    ['an assignment to _', '_ = fs::write(path, text);'],
    ['a name nobody reads', 'let _saved = fs::write(path, text);'],
    ['ok()', 'fs::write(path, text).ok();'],
    ['let _ on ok()', 'let _ = fs::write(path, text).ok();'],
    ['drop', 'drop(fs::write(path, text));'],
    ['an is_err that does nothing', 'if fs::write(path, text).is_err() {}'],
    ['an if let that does nothing', 'if let Err(_error) = fs::write(path, text) {}'],
    ['unwrap_or', 'fs::write(path, text).unwrap_or(());'],
    ['unwrap_or_default', 'fs::write(path, text).unwrap_or_default();'],
    ['unwrap_or_else', 'fs::write(path, text).unwrap_or_else(|_| ());'],
  ])('is reported behind %s', (_, statement) => {
    expect(droppedLines(inSave(statement))).toEqual([statement]);
  });

  it.each([
    ['an empty block', 'Err(_) => {}'],
    ['the unit value', 'Err(_) => (),'],
    ['a named error that is not read', 'Err(_error) => {}'],
    ['a wildcard', '_ => {}'],
  ])('is reported in a match whose failure arm is %s', (_, arm) => {
    const code = inSave(
      `match fs::write(path, text) {\n        Ok(()) => {}\n        ${arm}\n    }`,
    );

    expect(droppedLines(code)).toEqual(['match fs::write(path, text) {']);
  });

  it('is reported when the function answers success in its place', () => {
    const code =
      'pub fn save(path: &Path, text: &str) -> io::Result<()> {\n    fs::write(path, text).or_else(|_| Ok(()))\n}\n';

    expect(droppedLines(code)).toEqual(['fs::write(path, text).or_else(|_| Ok(()))']);
  });

  it.each([
    'fs::rename(path, path.with_extension("old")).ok();',
    'fs::copy(path, path.with_extension("old")).ok();',
    'fs::hard_link(path, "b").ok();',
    'std::process::Command::new("sync").status().ok();',
    'let _ = std::process::Command::new("git").arg("gc").output();',
  ])('is reported for other calls that change something: %s', (statement) => {
    expect(droppedLines(inSave(statement))).toEqual([statement]);
  });

  it('is reported for a write to a file, through a method or a macro', () => {
    const code =
      'use std::io::Write;\n\npub fn save(path: &Path, text: &str) -> io::Result<()> {\n    let mut file = fs::File::create(path)?;\n    file.write_all(text.as_bytes()).ok();\n    let _ = writeln!(file, "end");\n    file.sync_all().ok();\n    Ok(())\n}\n';

    expect(droppedLines(code)).toEqual([
      'file.write_all(text.as_bytes()).ok();',
      'let _ = writeln!(file, "end");',
      'file.sync_all().ok();',
    ]);
  });

  it('is reported for a function and a method of the project that return a Result', () => {
    const code = `${STORE}pub fn keep(path: &Path) -> io::Result<()> {\n    fs::write(path, "x")\n}\n\npub fn close(store: &Store, path: &Path) {\n    store.save(path).ok();\n    let _ = keep(path);\n}\n`;

    expect(droppedLines(code)).toEqual(['store.save(path).ok();', 'let _ = keep(path);']);
  });

  it('is reported after an await', () => {
    const code = `${ASYNC_STORE}pub async fn close(path: &Path) {\n    let _ = store(path).await;\n    tokio::fs::write(path, "y").await.ok();\n}\n`;

    expect(droppedLines(code)).toEqual([
      'let _ = store(path).await;',
      'tokio::fs::write(path, "y").await.ok();',
    ]);
  });

  it('is reported when a task returns it and nobody keeps the task', () => {
    const code = `${ASYNC_STORE}pub fn later(path: &'static Path) {\n    tokio::spawn(async move { store(path).await });\n    tokio::spawn(store(path));\n}\n`;

    expect(droppedLines(code)).toEqual([
      'tokio::spawn(async move { store(path).await });',
      'tokio::spawn(store(path));',
    ]);
  });
});
