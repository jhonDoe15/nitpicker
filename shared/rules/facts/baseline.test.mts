import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { exceptionMatcher } from '../exceptions.mts';
import { baselineFromFacts, readMovesFile } from './baseline.mts';
import { roleLookup } from './graph/reuse-modules.mts';
import { assertPolicy } from './typed/policy-check.mts';

const folder = mkdtempSync(path.join(tmpdir(), 'moves-'));

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

function movesFile(name: string, text: string): string {
  const file = path.join(folder, name);
  writeFileSync(file, text);
  return file;
}

describe('a moves file that does not list moves', () => {
  it('reads null as no moves', () => {
    expect(readMovesFile(movesFile('null.json', 'null'))).toEqual(new Map());
  });

  it.each([
    ['an object', '{"a.ts":"b.ts"}', 'moves file must hold a list of [from, to] pairs'],
    ['a bare name', '["a.ts"]', 'moves file entries must be [from, to] pairs'],
    ['a pair without a target', '[["a.ts"]]', 'moves file entries must be [from, to] pairs'],
  ])('rejects %s', (_name, text, message) => {
    expect(() => readMovesFile(movesFile('bad.json', text))).toThrow(message);
  });
});

describe('baseline facts without definitions', () => {
  it('knows of no definition in any file', () => {
    expect(baselineFromFacts({})('src/a.ts')).toEqual({ unchanged: false, definitions: [] });
  });
});

describe('the role of a file', () => {
  it('is production for a file that no module entry lists', () => {
    const roleOf = roleLookup([{ file: 'src/a.test.ts', role: 'test' }]);

    expect(['src/a.test.ts', 'src/a.ts'].map(roleOf)).toEqual(['test', 'production']);
  });
});

describe('a policy exception that names one glob', () => {
  it('is accepted and matches the files under it', () => {
    const exceptions = [{ rule: 'test-console-output', glob: 'tests/**' }];
    const isExcepted = exceptionMatcher(exceptions);

    expect(() => {
      assertPolicy({ exceptions });
    }).not.toThrow();
    expect(
      ['tests/a.ts', 'src/a.ts'].map((file) => isExcepted('test-console-output', file)),
    ).toEqual([true, false]);
  });
});
