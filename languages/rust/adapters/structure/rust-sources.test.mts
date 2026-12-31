import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { withEngineNotices } from '../../../../shared/engine/notices/notice-scope.mts';
import { isGeneratedRust, isTestLine, readRustSources, testSpans } from './rust-sources.mts';

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('testSpans', () => {
  it('stops at a commented closing brace and never runs into the next item', () => {
    const text = [
      '#[cfg(test)]',
      'mod tests {',
      '    fn a() {}',
      '} // tests',
      '',
      'fn prod() {',
      '}',
    ];

    expect(testSpans(text.join('\n'))).toEqual([[1, 4]]);
    expect(
      testSpans(['#[cfg(test)]', 'mod tests {', '} x', 'fn prod() {', '}'].join('\n')),
    ).toEqual([]);
  });

  it('reads cfg(all(test, ..)), one-line attributes, attribute arguments, comments and wrapped signatures', () => {
    const text = [
      '#[cfg(all(test, unix))]',
      'mod unix_tests {',
      '}',
      '#[cfg(test)] mod inline {',
      '}',
      '#[tokio::test(flavor = "multi_thread")]',
      '// a comment',
      'async fn runs(',
      '    a: u8,',
      ') {',
      '}',
    ];

    expect(testSpans(text.join('\n'))).toEqual([
      [1, 3],
      [4, 5],
      [6, 11],
    ]);
  });

  it('finds cfg(test) modules and test functions by their closing brace', () => {
    const text = [
      'pub fn add(a: i32, b: i32) -> i32 {',
      '    a + b',
      '}',
      '',
      '#[cfg(test)]',
      '#[allow(clippy::unwrap_used, reason = "tests")]',
      'mod tests {',
      '    use super::*;',
      '    #[test]',
      '    fn adds() {',
      '        assert_eq!(add(1, 2), 3);',
      '    }',
      '}',
      '',
      '#[tokio::test]',
      'async fn runs() {',
      '    work().await;',
      '}',
    ].join('\n');

    expect(testSpans(text)).toEqual([
      [5, 13],
      [15, 18],
    ]);
  });

  it('skips a cfg(test) module declared in another file and an unclosed block', () => {
    expect(testSpans('#[cfg(test)]\nmod tests;\n')).toEqual([]);
    expect(testSpans('#[cfg(test)]\nmod tests {\n    fn x() {}\n')).toEqual([]);
  });

  it('skips a test attribute that ends the file with no item after it', () => {
    expect(testSpans('fn a() {}\n#[test]\n// nothing follows')).toEqual([]);
  });

  it('reads past lines indented less than a nested module', () => {
    const text = ['mod outer {', '    #[cfg(test)]', '    mod tests {', '  // odd', '    }', '}'];

    expect(testSpans(text.join('\n'))).toEqual([[2, 5]]);
  });
});

describe('readRustSources', () => {
  it('reads .rs files outside target/, marking test folders and test files', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'rust-sources-'));
    roots.push(root);
    for (const folder of ['src', 'tests', 'benches', 'target/debug']) {
      mkdirSync(path.join(root, folder), { recursive: true });
    }
    writeFileSync(path.join(root, 'src/lib.rs'), 'pub fn a() {}\n');
    writeFileSync(path.join(root, 'src/tests.rs'), 'fn t() {}\n');
    writeFileSync(path.join(root, 'tests/api.rs'), 'fn t() {}\n');
    writeFileSync(path.join(root, 'benches/speed.rs'), 'fn b() {}\n');
    writeFileSync(path.join(root, 'target/debug/build.rs'), 'fn g() {}\n');
    writeFileSync(path.join(root, 'src/notes.md'), '# notes\n');

    const sources = readRustSources(root);

    expect(sources.map(({ path: file, test }) => `${file} ${String(test)}`)).toEqual([
      'benches/speed.rs true',
      'src/lib.rs false',
      'src/tests.rs true',
      'tests/api.rs true',
    ]);
    expect(isTestLine(sources[1] ?? { test: false, testLines: [] }, 1)).toBe(false);
  });
});

describe.skipIf(findEngine({}) === undefined)('test modules declared in another file', () => {
  it('marks the files another file declares as #[cfg(test)] modules', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'rust-sources-'));
    roots.push(root);
    mkdirSync(path.join(root, 'src/fixtures'), { recursive: true });
    writeFileSync(
      path.join(root, 'src/lib.rs'),
      '#[cfg(test)]\nmod fixtures;\nmod used;\n#[cfg(not(test))]\nmod real;\n',
    );
    for (const file of ['fixtures/mod.rs', 'fixtures/rows.rs', 'used.rs', 'real.rs']) {
      writeFileSync(path.join(root, 'src', file), 'pub fn a() {}\n');
    }

    const sources = readRustSources(root);

    expect(sources.filter(({ test }) => test).map(({ path: file }) => file)).toEqual([
      'src/fixtures/mod.rs',
      'src/fixtures/rows.rs',
    ]);
  });
});

describe('the search for test modules declared in other files', () => {
  it('says so when the engine does not run it', async () => {
    const root = mkdtempSync(path.join(tmpdir(), 'rust-sources-'));
    roots.push(root);
    writeFileSync(path.join(root, 'lib.rs'), 'pub fn a() {}\n');

    const { runNotes } = await withEngineNotices(() =>
      Promise.resolve(readRustSources(root, { NITPICKER_STRUCTURE_ENGINE: 'off' })),
    );

    expect(runNotes.map(({ message }) => message.split(' did not run')[0])).toEqual([
      'The search for Rust test modules declared in other files',
    ]);
  });
});

describe('isGeneratedRust', () => {
  it.each([
    ['src/generated/pbjson.rs', 'pub struct Row {}\n'],
    ['src/generated/v1/pbjson.rs', 'pub struct Row {}\n'],
    ['crates/api/src/generated/pbjson.rs', 'pub struct Row {}\n'],
    ['crates\\api\\src\\generated\\pbjson.rs', 'pub struct Row {}\n'],
    [
      'src/client.rs',
      '// File generated from our OpenAPI spec by Castiron. See CONTRIBUTING.md for details.\n',
    ],
    ['src/schema.rs', '// automatically generated by the FlatBuffers compiler, do not modify\n'],
    ['src/proto.rs', '// @generated\n'],
  ])('marks %s as generated', (file, text) => {
    expect(isGeneratedRust({ path: file, text })).toBe(true);
  });

  it.each([
    ['src/generated.rs', 'pub struct Row {}\n'],
    ['src/api/generated/pbjson.rs', 'pub struct Row {}\n'],
    ['generated/pbjson.rs', 'pub struct Row {}\n'],
    ['src/generated_code/pbjson.rs', 'pub struct Row {}\n'],
    ['mysrc/generated/pbjson.rs', 'pub struct Row {}\n'],
    ['src/wrapper.rs', '// Wraps the file generated from our OpenAPI spec by Castiron.\n'],
    [
      'src/wrapper.rs',
      '// Wraps code automatically generated by the FlatBuffers compiler, do not modify\n',
    ],
  ])('keeps hand-written %s checked', (file, text) => {
    expect(isGeneratedRust({ path: file, text })).toBe(false);
  });
});
