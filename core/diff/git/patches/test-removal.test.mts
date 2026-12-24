import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { commit, fixtureGit } from '../test-support/git-repository.mts';
import { writeFiles } from '../test-support/fixture-files.mts';
import { removedTestTargetsOf } from './test-removal/targets.mts';
import { isTestFile, parseNumstat, readTestRemoval, removesTest } from './test-removal.mts';

const roots: string[] = [];
const IMPORT_A = "import { a } from './a.ts';\n";
const IMPORT_B = "import { b } from './b.ts';\n";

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

describe('removesTest', () => {
  const entry = (file: string, added: number, removed: number) => ({ file, added, removed });

  it.each([
    ['a test file that lost lines', entry('tests/test_a.py', 1, 4), undefined, true],
    ['a test file that only grew', entry('tests/test_a.py', 4, 1), undefined, false],
    ['a repaired assertion', entry('tests/test_a.py', 1, 1), undefined, false],
    ['a source file that lost lines', entry('src/a.py', 0, 9), undefined, false],
    ['a binary test file', entry('tests/a.bin', Number.NaN, Number.NaN), undefined, false],
    ['a shorter file with the same cases', entry('a.test.ts', 0, 6), { base: 3, head: 3 }, false],
    ['a file with a case less', entry('a.test.ts', 0, 6), { base: 3, head: 2 }, true],
    ['a longer file with a case less', entry('a.test.ts', 9, 1), { base: 3, head: 2 }, true],
    ['a file with a case more', entry('a.test.ts', 0, 6), { base: 3, head: 4 }, false],
    ['a source file with a case less', entry('src/a.ts', 0, 6), { base: 3, head: 2 }, false],
  ])('%s: %s', (_name, change, cases, expected) => {
    expect(removesTest(change, cases)).toBe(expected);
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

  it('follows an index file named with its extension', () => {
    const texts = new Map([
      ['app/a.test.ts', "import { a } from './hints/index.mts';"],
      ['app/hints/index.mts', "export { a } from './a.mts';"],
      ['app/hints/a.mts', 'export const a = 1;'],
    ]);

    expect(targets(['app/a.test.ts'], texts, 'app')).toEqual(
      new Set(['hints/index.mts', 'hints/a.mts']),
    );
  });

  it('makes the targets relative to the project', () => {
    const texts = new Map([
      ['app/a.test.ts', "import { a } from './a.ts';\nimport 'vitest';"],
      ['app/a.ts', 'export const a = 1;'],
    ]);

    expect(targets(['app/a.test.ts'], texts, 'app')).toEqual(new Set(['a.ts']));
  });

  it.each([
    ['missing', []],
    ['malformed', [['tsconfig.json', '{ invalid']]],
  ] as const)('widens for %s config text', (_, config) => {
    const texts = new Map<string, string>([
      ['a.test.ts', "import './a.ts';"],
      ['a.ts', "import 'some-package';"],
      ...config,
    ]);
    const files = new Set([...texts.keys(), 'tsconfig.json']);

    expect(
      removedTestTargetsOf(['a.test.ts'], { project: '', files, read: () => texts }),
    ).toBeUndefined();
  });

  it('widens when the removed test reaches too many files', () => {
    const files = Array.from({ length: 4096 }, (_, index) => `./source-${String(index)}.ts`);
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

  it('counts every file of the language as a target of a removed test in another language', () => {
    const texts = new Map([
      ['app/src/test/java/a/ATest.java', 'import a.A;'],
      ['app/src/main/java/a/A.java', 'class A {}'],
      ['app/src/main/kotlin/a/B.kt', 'class B'],
      ['app/engine/tests/a.rs', 'use a::A;'],
      ['app/engine/src/a.rs', 'pub struct A;'],
      ['app/web/a.ts', 'export const a = 1;'],
      ['lib/C.java', 'class C {}'],
    ]);

    expect(targets(['app/src/test/java/a/ATest.java'], texts, 'app')).toEqual(
      new Set(['src/test/java/a/ATest.java', 'src/main/java/a/A.java', 'src/main/kotlin/a/B.kt']),
    );
    expect(targets(['app/engine/tests/a.rs'], texts, 'app')).toEqual(
      new Set(['engine/tests/a.rs', 'engine/src/a.rs']),
    );
  });

  it('knows no targets when a removed test is in a language it cannot place', () => {
    const texts = new Map([['tests/a.sh', 'source ./a.sh']]);

    expect(targets(['tests/a.sh'], texts, '')).toBeUndefined();
  });

  it('does not read import words in text as imports', () => {
    const texts = new Map([
      [
        'a.test.ts',
        [
          "import { a } from './a.ts';",
          'const note = "Kotlin `require`/`check` and their import (`Objects.requireNonNull`)";',
        ].join('\n'),
      ],
      ['a.ts', 'export const a = 1;'],
    ]);

    expect(targets(['a.test.ts'], texts, '')).toEqual(new Set(['a.ts']));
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
    ['imports a bare index', new Map([['a.test.ts', "import './a.ts';\nimport './index';"]])],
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
      'app/a.test.ts': `${IMPORT_A}it('one', () => {});\nit('two', () => {});\n`,
      'app/b.test.ts': `${IMPORT_B}it('one', () => {});\nit('two', () => {});\n`,
    });
    commit(root, 'base');
    writeFiles(root, { 'app/a.test.ts': `${IMPORT_A}it('one', () => {});\n` });
    fixtureGit(root, ['mv', 'app/b.test.ts', 'app/c.test.ts']);
    writeFiles(root, { 'app/c.test.ts': `${IMPORT_B}it('one', () => {});\n` });
    commit(root, 'head');
    const [mergeBaseSha = '', headSha = ''] = fixtureGit(root, ['rev-parse', 'HEAD~1', 'HEAD'])
      .trim()
      .split('\n');
    return { root, mergeBaseSha, headSha };
  }

  it('reads the base text of each test that lost cases, renamed ones by their base path', () => {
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
      'app/a.test.ts': "import './a.ts';\nimport '@app/b';\nit('one', () => {});\n",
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

  it('reads the tests of a project folder whose name is a Git pattern, and no other', () => {
    const { root } = repository();
    writeFiles(root, {
      'app[1].test.ts/a.test.ts': "it('one', () => {});\n",
      'app1.test.ts': "it('two', () => {});\n",
    });
    commit(root, 'two projects');
    const base = fixtureGit(root, ['rev-parse', 'HEAD']).trim();
    fixtureGit(root, ['rm', '-q', 'app1.test.ts']);
    commit(root, 'remove the test of the other');
    const headSha = fixtureGit(root, ['rev-parse', 'HEAD']).trim();
    const removed = ['app[1].test.ts', 'app1.test.ts'].map(
      (projectRelativePath) =>
        readTestRemoval({ repositoryRoot: root, mergeBaseSha: base, headSha, projectRelativePath })
          .testsRemoved,
    );

    expect(removed).toEqual([false, true]);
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

describe('what counts as removed test content', () => {
  function removal(base: Readonly<Record<string, string>>, head: Readonly<Record<string, string>>) {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-test-removal-')));
    roots.push(root);
    fixtureGit(root, ['init', '-q', '--initial-branch=main']);
    writeFiles(root, base);
    commit(root, 'base');
    for (const file of Object.keys(base)) {
      if (!(file in head)) fixtureGit(root, ['rm', '-q', file]);
    }
    writeFiles(root, head);
    commit(root, 'head');
    const [mergeBaseSha = '', headSha = ''] = fixtureGit(root, ['rev-parse', 'HEAD~1', 'HEAD'])
      .trim()
      .split('\n');
    return readTestRemoval({
      repositoryRoot: root,
      mergeBaseSha,
      headSha,
      projectRelativePath: 'app',
    }).testsRemoved;
  }

  const CASES =
    "it('a', () => {});\nit.each([1, 2])('b %s', () => {});\ntest.skipIf(true)('c', () => {});\n";

  it('does not count a test file that only has fewer lines', () => {
    const longer = `import { unused } from './x.ts';\nimport {\n  a,\n  b,\n} from './y.ts';\n${CASES}`;
    const shorter = `import { a, b } from './y.ts';\n${CASES}`;

    expect(removal({ 'app/a.test.ts': longer }, { 'app/a.test.ts': shorter })).toBe(false);
  });

  it.each([
    ['plain', "it('a', () => {});"],
    ['table', "it.each([1, 2])('b %s', () => {});"],
    ['skipIf', "test.skipIf(true)('c', () => {});"],
  ])('counts a deleted %s case', (_name, removed) => {
    const base = `${CASES}${removed.replace("'", "'z")}\n`;
    const head = CASES;

    expect(removal({ 'app/a.test.ts': base }, { 'app/a.test.ts': head })).toBe(true);
  });

  it('counts a test file that was deleted', () => {
    expect(
      removal(
        { 'app/a.test.ts': CASES, 'app/keep.ts': 'export {};\n' },
        { 'app/keep.ts': 'export {};\n' },
      ),
    ).toBe(true);
  });

  it('keeps the line rule for a file type whose cases are not counted', () => {
    const base = {
      'app/src/test/java/ATest.java': 'class ATest {\n  void a() {}\n  void b() {}\n}\n',
    };

    expect(
      removal(base, { 'app/src/test/java/ATest.java': 'class ATest {\n  void a() {}\n}\n' }),
    ).toBe(true);
    expect(
      removal(base, {
        'app/src/test/java/ATest.java': `${base['app/src/test/java/ATest.java']}\n`,
      }),
    ).toBe(false);
  });
});
