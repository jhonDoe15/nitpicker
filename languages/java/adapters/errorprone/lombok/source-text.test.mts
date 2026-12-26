import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { compiledSources, projectSources, sourceReader, type SourceLists } from './source-text.mts';

const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function reportRootWith(argumentFiles: Readonly<Record<string, readonly string[]>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-source-text-'));
  roots.push(root);
  mkdirSync(path.join(root, 'errorprone'));
  for (const [name, lines] of Object.entries(argumentFiles)) {
    writeFileSync(path.join(root, 'errorprone', name), lines.map((line) => `${line}\n`).join(''));
  }
  return root;
}

describe('sourceReader', () => {
  it('decodes each source with the encoding its compile used, so offsets match javac', () => {
    const root = reportRootWith({});
    const latin = path.join(root, 'Latin.java');
    const plain = path.join(root, 'Plain.java');
    writeFileSync(latin, Buffer.from([0x2f, 0x2f, 0xc3, 0xa9, 0x0a, 0x40]));
    writeFileSync(plain, '﻿// é\n@');
    writeFileSync(
      path.join(root, 'errorprone/main.args'),
      ['-d', 'x', '-encoding', 'ISO-8859-1', '--sources', latin, ''].join('\n'),
    );
    writeFileSync(
      path.join(root, 'errorprone/test.args'),
      ['-d', 'y', '--sources', plain, ''].join('\n'),
    );
    const read = sourceReader(root);

    expect([read(latin), read(plain), read(path.join(root, 'Missing.java'))]).toStrictEqual([
      '//Ã©\n@',
      '﻿// é\n@',
      '',
    ]);
  });

  it('accepts Java charset names that are not WHATWG labels, one character per byte', () => {
    const root = reportRootWith({});
    const file = path.join(root, 'A.java');
    writeFileSync(file, Buffer.from([0xc3, 0xa9, 0x41]));
    writeFileSync(
      path.join(root, 'errorprone/main.args'),
      ['-encoding', 'Cp1252', '--sources', file, ''].join('\n'),
    );

    expect(sourceReader(root)(file).indexOf('A')).toBe(2);
  });

  it('lists the whole source set of a planned compile, not only the files Error Prone still compiles', () => {
    const root = reportRootWith({
      'main.args': [
        '-d',
        'x',
        '--whole-source=/a/A.java',
        '--whole-source=/a/B.java',
        '--narrowed',
        '--sources',
        '/a/A.java',
      ],
      'test.args': ['-d', 'y', '--whole-source=/a/T.java', '--sources'],
      'other.args': ['-d', 'z', '--sources', '/a/O.java'],
    });

    expect(compiledSources(root).toSorted()).toStrictEqual([
      '/a/A.java',
      '/a/B.java',
      '/a/O.java',
      '/a/T.java',
    ]);
  });

  it('reads argument files with CRLF line endings', () => {
    const root = reportRootWith({});
    writeFileSync(
      path.join(root, 'errorprone/main.args'),
      '-encoding\r\nutf-8\r\n--sources\r\n/a/A.java\r\n',
    );

    expect(compiledSources(root)).toStrictEqual(['/a/A.java']);
  });
});

describe('projectSources', () => {
  it('keys a file it did not compile without an encoding', () => {
    const { keyOf } = projectSources([reportRootWith({ 'main.args': ['-encoding'] })]);

    expect(keyOf('A.java')).toBe('\0A.java');
  });

  it('reads the source list of each report root once for all modules of a run', () => {
    const [first, second] = ['/a/A.java', '/b/B.java'].map((file) =>
      reportRootWith({ 'main.args': ['--sources', file] }),
    );
    const lists: SourceLists = new Map();
    const reportRoots = [String(first), String(second)];
    const { sources } = projectSources(reportRoots, lists);
    for (const root of reportRoots) rmSync(root, { recursive: true });

    expect(projectSources(reportRoots.toReversed(), lists).sources).toEqual(sources.toReversed());
    expect(projectSources(reportRoots).sources).toEqual([]);
  });
});

describe('a report root without argument files', () => {
  it('compiled nothing and reads any file as UTF-8', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-source-text-'));
    roots.push(root);
    const file = path.join(root, 'A.java');
    writeFileSync(file, 'é');

    expect([compiledSources(root), sourceReader(root)(file)]).toEqual([[], 'é']);
  });
});
