import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  isStrictlyInside,
  filesEndingWith,
  filesUnder,
  pathInside,
  readBoundedText,
  readJsonFile,
  readTextIfExists,
} from './filesystem.mts';

describe('pathInside', () => {
  it('resolves a path inside the root and refuses one that leaves it', () => {
    const root = path.resolve('/project');

    expect(
      ['src/a.ts', '..', '../other/a.ts', '/etc/passwd', '..cache/a.ts'].map((relative) =>
        pathInside(root, relative),
      ),
    ).toEqual([
      path.join(root, 'src/a.ts'),
      undefined,
      undefined,
      undefined,
      path.join(root, '..cache/a.ts'),
    ]);
  });
});

describe('isStrictlyInside', () => {
  it.each([
    ['/p/a', true],
    ['/p/..well-known', true],
    ['/p', false],
    ['/', false],
    ['/q', false],
  ])('says whether %s is below /p', (candidate, inside) => {
    expect(isStrictlyInside(path.resolve('/p'), path.resolve(candidate))).toBe(inside);
  });
});

describe('filesEndingWith', () => {
  it('lists the files with the extension under each existing directory, sorted', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'files-ending-'));
    try {
      mkdirSync(path.join(root, 'a/b'), { recursive: true });
      writeFileSync(path.join(root, 'a/b/Two.kt'), '');
      writeFileSync(path.join(root, 'a/One.kt'), '');
      writeFileSync(path.join(root, 'a/Skip.java'), '');

      expect(filesEndingWith([path.join(root, 'a'), path.join(root, 'missing')], '.kt')).toEqual([
        path.join(root, 'a/One.kt'),
        path.join(root, 'a/b/Two.kt'),
      ]);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});

describe('readBoundedText', () => {
  it('reads a file inside the root and nothing for a path outside it, a missing file or a big one', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'bounded-text-'));
    try {
      writeFileSync(path.join(root, 'a.txt'), 'hello');

      expect(
        ['a.txt', '../a.txt', 'missing.txt'].map((file) => readBoundedText(root, file, 10)),
      ).toEqual(['hello', undefined, undefined]);
      expect(readBoundedText(root, 'a.txt', 4)).toBeUndefined();
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});

describe('readTextIfExists', () => {
  it('reads a file, answers empty for a missing one and rethrows any other failure', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'text-if-exists-'));
    try {
      writeFileSync(path.join(root, 'a.txt'), 'hello');

      expect(readTextIfExists(path.join(root, 'a.txt'))).toBe('hello');
      expect(readTextIfExists(path.join(root, 'missing.txt'))).toBe('');
      expect(() => readTextIfExists(root)).toThrow(
        'EISDIR: illegal operation on a directory, read',
      );
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});

describe('filesUnder', () => {
  it('skips a folder that vanishes after its parent lists it and keeps walking the rest', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'files-under-vanish-'));
    try {
      const scratch = path.join(root, 'a/scratch');
      mkdirSync(path.join(scratch, 'report'), { recursive: true });
      writeFileSync(path.join(root, 'a/One.ts'), '');
      writeFileSync(path.join(scratch, 'report/Two.ts'), '');

      const found = [
        ...filesUnder(root, {
          skipDirectory: (absolute) => {
            if (absolute === scratch) {
              rmSync(scratch, { recursive: true, force: true });
            }
            return false;
          },
        }),
      ];

      expect(found).toEqual([path.join(root, 'a/One.ts')]);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('throws when the root itself cannot be read', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'files-under-root-'));
    try {
      expect(() => [...filesUnder(path.join(root, 'missing'))]).toThrow('ENOENT');
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});

describe('readJsonFile', () => {
  it('reports a cut-off file as a syntax error that names it', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'read-json-'));
    try {
      const file = path.join(root, 'report.json');
      writeFileSync(file, '{"classes":');

      expect(() => readJsonFile(file)).toThrow(
        new SyntaxError(`${file} is not valid JSON, so it cannot be read`),
      );
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});
