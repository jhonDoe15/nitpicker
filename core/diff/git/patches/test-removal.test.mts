import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { commit, fixtureGit } from '../test-support/git-repository.mts';
import { writeFiles } from '../test-support/fixture-files.mts';
import { removedTestTargetsOf } from './test-removal/targets.mts';
import { isTestFile, parseNumstat, readTestRemoval, removesTests } from './test-removal.mts';

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

describe('which files are tests', () => {
  it.each([
    ['tests/test_a.py', true],
    ['src/test/java/a/AppTest.java', true],
    ['src/__tests__/a.ts', true],
    ['src/a.spec.ts', true],
    ['src/a.test.mjs', true],
    ['app/conftest.py', true],
    ['src/main/kotlin/a/AppIT.kt', true],
    ['src/main/java/a/App.java', false],
    ['src/latest.ts', false],
    ['src/attest.py', false],
  ])('%s: %s', (file, expected) => {
    expect(isTestFile(file)).toBe(expected);
  });
});

describe('reading the numstat output', () => {
  it('reads plain entries and renames', () => {
    const output = ['1\t2\ta.py', '3\t4\t', 'old.py', 'new.py', '-\t-\timage.png', ''].join('\0');

    expect(parseNumstat(output)).toEqual([
      { added: 1, removed: 2, file: 'a.py' },
      { added: 3, removed: 4, file: 'new.py', baseFile: 'old.py' },
      { added: Number.NaN, removed: Number.NaN, file: 'image.png' },
    ]);
  });
});

describe('removesTests', () => {
  it.each([
    ['a test file that lost lines', [{ added: 1, removed: 4, file: 'tests/test_a.py' }], true],
    ['a test file that only grew', [{ added: 4, removed: 1, file: 'tests/test_a.py' }], false],
    ['a repaired assertion', [{ added: 1, removed: 1, file: 'tests/test_a.py' }], false],
    ['a source file that lost lines', [{ added: 0, removed: 9, file: 'src/a.py' }], false],
    [
      'a binary test file',
      [{ added: Number.NaN, removed: Number.NaN, file: 'tests/a.bin' }],
      false,
    ],
  ])('%s: %s', (_name, entries, expected) => {
    expect(removesTests(entries)).toBe(expected);
  });
});

describe('the code a removed test imported', () => {
  function targets(
    testFiles: readonly string[],
    texts: ReadonlyMap<string, string>,
    project: string,
  ) {
    return removedTestTargetsOf(testFiles, {
      project,
      files: new Set(texts.keys()),
      read: () => texts,
    });
  }

  it('resolves relative imports, mocks and requires next to the test file', () => {
    const text = [
      "import { a } from './a.mts';",
      "import type { B } from '../src/b.js';",
      "vi.mock('../src/c', () => ({}));",
      "const d = require('./d.cjs');",
      "import { e } from '@vitest/runner';",
      "const label = 'just ./text';",
    ].join('\n');

    const files = ['tests/a.mts', 'src/b.ts', 'src/c/index.ts', 'tests/d.cjs'];
    const texts = new Map(files.map((file) => [`app/${file}`, 'export {};']));
    texts.set('app/tests/x.test.ts', text);
    texts.set('tsconfig.json', '{ "compilerOptions": { "paths": { "@app/*": ["./*"] } } }');

    expect(targets(['app/tests/x.test.ts'], texts, 'app')).toEqual(new Set(files));
  });

  it('makes the targets relative to the project', () => {
    const texts = new Map([
      ['app/a.test.ts', "import { a } from './a.ts';\nimport 'vitest';"],
      ['app/a.ts', 'export const a = 1;'],
    ]);

    expect(targets(['app/a.test.ts'], texts, 'app')).toEqual(new Set(['a.ts']));
  });

  it.each([undefined, '{ invalid'])(
    'widens for missing or malformed config text (%s)',
    (config) => {
      const texts = new Map([
        ['a.test.ts', "import './a.ts';"],
        ['a.ts', "import 'some-package';"],
      ]);
      if (config !== undefined) {
        texts.set('tsconfig.json', config);
      }
      const files = new Set([...texts.keys(), 'tsconfig.json']);

      expect(
        removedTestTargetsOf(['a.test.ts'], { project: '', files, read: () => texts }),
      ).toBeUndefined();
    },
  );

  it('widens when the removed test reaches too many files', () => {
    const files = Array.from({ length: 512 }, (_, index) => `./source-${String(index)}.ts`);
    const texts = new Map(files.map((file) => [file.slice(2), 'export {};']));
    texts.set('a.test.ts', files.map((file) => `import '${file}';`).join('\n'));

    expect(targets(['a.test.ts'], texts, '')).toBeUndefined();
  });

  it('knows no targets when a removed test imports code outside the project folder', () => {
    const texts = new Map([['app/a.test.ts', "import '../lib/b.ts';"]]);

    expect(targets(['app/a.test.ts'], texts, 'app')).toBeUndefined();
  });

  it('leaves out test data, which no test runner loads as a test', () => {
    const texts = new Map([
      ['tests/a.test.ts', "import { a } from '../a.ts';"],
      ['tests/expected/a.json', '{}'],
      ['a.ts', 'export const a = 1;'],
    ]);

    expect(targets(['tests/a.test.ts', 'tests/expected/a.json'], texts, '')).toEqual(
      new Set(['a.ts']),
    );
    expect(targets(['tests/expected/a.json'], texts, '')).toEqual(new Set());
  });

  it('knows no targets when a removed test is in another language', () => {
    const texts = new Map([['src/test/java/a/ATest.java', 'import a.A;']]);

    expect(targets(['src/test/java/a/ATest.java'], texts, '')).toBeUndefined();
  });

  it.each([
    '{ "compilerOptions": { "paths": { "@app/feature": ["./feature.ts"] } } }',
    '{ "extends": "./base.json" }',
  ])('falls back for aliases reached through another source file (%s)', (config) => {
    const texts = new Map([
      ['app/a.test.ts', "import './a.ts';"],
      ['app/a.ts', "export { feature } from '@app/feature';"],
      ['app/tsconfig.json', config],
    ]);

    expect(targets(['app/a.test.ts'], texts, 'app')).toBeUndefined();
  });

  it.each([
    ['imports nothing relative', new Map([['a.test.ts', "import { a } from '@app/a';"]])],
    ['cannot be read at the base', new Map<string, string>()],
    ['imports code outside the project', new Map([['a.test.ts', "import '../lib/b.ts';"]])],
    ['imports through an alias', new Map([['a.test.ts', "import './a.ts';\nimport '#/b';"]])],
    ['imports a barrel', new Map([['a.test.ts', "import './a.ts';\nimport '../index.ts';"]])],
    ['imports a directory', new Map([['a.test.ts', "import './a.ts';\nimport '..';"]])],
    [
      'imports a missing file',
      new Map([['a.test.ts', "import './a.ts';\nimport './missing.ts';"]]),
    ],
    [
      'imports a computed path',
      new Map([['a.test.ts', ['await import(`./cases/$', '{name}.ts`);'].join('')]]),
    ],
  ])('knows no targets when a removed test %s', (_name, texts) => {
    texts.set('a.ts', 'export const a = 1;');
    expect(targets(['a.test.ts'], texts, '')).toBeUndefined();
  });
});

describe('reading the removed tests from git', () => {
  function repository(): { root: string; mergeBaseSha: string; headSha: string } {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-test-removal-')));
    roots.push(root);
    fixtureGit(root, ['init', '-q', '--initial-branch=main']);
    writeFiles(root, {
      'app/a.ts': "export { a } from './util.js';\n",
      'app/util.ts': "import './a.ts';\nexport const a = 1;\n",
      'app/b.ts': 'export const b = 2;\n',
      'app/a.test.ts': "import { a } from './a.ts';\nexpect(a).toBe(1);\nexpect(a).toBe(1);\n",
      'app/b.test.ts': "import { b } from './b.ts';\nexpect(b).toBe(2);\nexpect(b).toBe(2);\n",
    });
    commit(root, 'base');
    writeFiles(root, { 'app/a.test.ts': "import { a } from './a.ts';\n" });
    fixtureGit(root, ['mv', 'app/b.test.ts', 'app/c.test.ts']);
    writeFiles(root, { 'app/c.test.ts': "import { b } from './b.ts';\n" });
    commit(root, 'head');
    const [mergeBaseSha = '', headSha = ''] = fixtureGit(root, ['rev-parse', 'HEAD~1', 'HEAD'])
      .trim()
      .split('\n');
    return { root, mergeBaseSha, headSha };
  }

  it('reads the base text of each test that lost lines, renamed ones by their base path', () => {
    const { root, mergeBaseSha, headSha } = repository();

    expect(
      readTestRemoval({ repositoryRoot: root, mergeBaseSha, headSha, projectRelativePath: 'app' }),
    ).toEqual({ testsRemoved: true, removedTestTargets: new Set(['a.ts', 'b.ts', 'util.ts']) });
  });

  it('widens the whole check when a removed test reached a scoped tsconfig alias', () => {
    const { root, mergeBaseSha } = repository();
    fixtureGit(root, ['checkout', '--detach', mergeBaseSha]);
    writeFiles(root, {
      'app/tsconfig.json': '{ "compilerOptions": { "paths": { "@app/*": ["./*"] } } }',
      'app/a.test.ts': "import './a.ts';\nimport '@app/b';\n",
    });
    commit(root, 'alias at base');
    const base = fixtureGit(root, ['rev-parse', 'HEAD']).trim();
    fixtureGit(root, ['rm', 'app/a.test.ts', 'app/tsconfig.json']);
    commit(root, 'remove aliased test');
    const headSha = fixtureGit(root, ['rev-parse', 'HEAD']).trim();

    expect(
      readTestRemoval({
        repositoryRoot: root,
        mergeBaseSha: base,
        headSha,
        projectRelativePath: 'app',
      }),
    ).toEqual({ testsRemoved: true, removedTestTargets: undefined });
  });

  it('reports no removal when the tests only grew', () => {
    const { root, headSha } = repository();

    expect(
      readTestRemoval({
        repositoryRoot: root,
        mergeBaseSha: headSha,
        headSha,
        projectRelativePath: 'app',
        baseProjectRelativePath: 'app',
      }),
    ).toEqual({ testsRemoved: false, removedTestTargets: undefined });
  });
});
