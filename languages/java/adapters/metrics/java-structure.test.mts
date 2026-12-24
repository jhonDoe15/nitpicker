import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import {
  nestedCheckout,
  useGitCheckouts,
} from '../../../../core/diff/git/test-support/git-checkout.mts';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { RULE_IDS } from '../../../../shared/policy.mts';
import { readJavaFileLimitFindings, readJavaStructureFindings } from './java-structure.mts';
import { existingRoot } from './duplicate-views.mts';
import type { JavaFinding } from '../typed/java-values.mts';

const FILE = 'src/main/java/demo/Big.java';
const SOURCE = ['class Big {', '  int big(int a) {', '    return a;', '  }', '}', ''].join('\n');

let projectRoot: string;
const { gitCheckout } = useGitCheckouts();
let reportRoot: string;

const method = (overrides: Record<string, unknown> = {}) => ({
  file: FILE,
  name: 'Big.big',
  start: 2,
  end: 4,
  lines: 3,
  statements: 1,
  maxControlNesting: 0,
  parameters: 1,
  ...overrides,
});

function useStructureProject(): void {
  beforeEach(() => {
    projectRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-structure-'));
    reportRoot = path.join(projectRoot, 'build/nitpicker');
    mkdirSync(reportRoot, { recursive: true });
    mkdirSync(path.join(projectRoot, path.dirname(FILE)), { recursive: true });
  });

  afterEach(() => {
    rmSync(projectRoot, { recursive: true, force: true });
  });
}

function readWith(entries: readonly unknown[], source = SOURCE) {
  writeFileSync(path.join(projectRoot, FILE), source);
  writeFileSync(path.join(reportRoot, 'structure.json'), JSON.stringify(entries));
  return readJavaStructureFindings(reportRoot, projectRoot);
}

describe('Java structure findings', () => {
  useStructureProject();

  it('reports nothing without a report and for methods within the limits', () => {
    expect(readJavaStructureFindings(reportRoot, projectRoot)).toEqual([]);
    expect(
      readWith([method({ lines: 50, statements: 15, maxControlNesting: 2, parameters: 3 })]),
    ).toEqual([]);
  });

  it('fails a method whose cyclomatic complexity is above the limit', () => {
    const findings = readWith([
      method({ complexity: 16 }),
      method({ name: 'Big.ok', complexity: 15 }),
    ]);

    expect(findings.map(({ rule, message }) => [rule, message])).toEqual([
      [
        RULE_IDS.functionComplexity,
        'Big.big has cyclomatic complexity 16; limit is 15. Move each group of branches into a function named for the decision it makes, or replace a branch chain with a lookup. If this is intended, add {"rule":"function-complexity-limit","paths":["src/main/java/demo/Big.java"],"function":"Big.big","reason":"..."} to "exceptions" in nitpicker.config.json.',
      ],
    ]);
  });

  it('fails each metric over its limit with the TypeScript rule ids and messages', () => {
    const findings = readWith([
      method({ lines: 51, statements: 16, maxControlNesting: 3, parameters: 4 }),
    ]);

    expect(
      findings.map(({ rule, message, classification, tool }) => [
        rule,
        message,
        classification,
        tool,
      ]),
    ).toEqual([
      [
        RULE_IDS.functionLines,
        'Big.big has 51 lines; limit is 50. If this is intended, add {"rule":"function-lines-limit","paths":["src/main/java/demo/Big.java"],"function":"Big.big","reason":"..."} to "exceptions" in nitpicker.config.json.',
        'enforceable',
        'structure',
      ],
      [
        RULE_IDS.functionStatements,
        'Big.big has 16 statements; limit is 15. Split by responsibility and name each part for what it checks or does. If this is intended, add {"rule":"function-statements-limit","paths":["src/main/java/demo/Big.java"],"function":"Big.big","reason":"..."} to "exceptions" in nitpicker.config.json.',
        'enforceable',
        'structure',
      ],
      [
        RULE_IDS.functionControlNesting,
        'Big.big nests control flow 3 deep (limit 2). Return early instead of nesting. If this is intended, add {"rule":"function-control-nesting-limit","paths":["src/main/java/demo/Big.java"],"function":"Big.big","reason":"..."} to "exceptions" in nitpicker.config.json.',
        'enforceable',
        'structure',
      ],
      [
        RULE_IDS.functionParameters,
        'Big.big has 4 parameters; limit is 3. If this is intended, add {"rule":"function-parameters-limit","paths":["src/main/java/demo/Big.java"],"function":"Big.big","reason":"..."} to "exceptions" in nitpicker.config.json.',
        'enforceable',
        'structure',
      ],
    ]);
    expect(findings[0]).toEqual({
      tool: 'structure',
      rule: 'function-lines-limit',
      path: FILE,
      identity: 'function:Big.big:occurrence:1:source:796ab01f9eb19cf455b6cda2',
      message:
        'Big.big has 51 lines; limit is 50. If this is intended, add {"rule":"function-lines-limit","paths":["src/main/java/demo/Big.java"],"function":"Big.big","reason":"..."} to "exceptions" in nitpicker.config.json.',
      classification: 'enforceable',
      symbol: 'Big.big',
      ratchet: {
        key: 'function:Big.big:occurrence:1:lines',
        declarationKey: 'function:Big.big:declaration:c9e872d07a659316b3922eaa:lines',
        value: 51,
        worseMessage:
          'Big.big grew from {base} to 51 lines (limit 50). Put new code in a new function. If this is intended, add {"rule":"function-lines-limit","paths":["src/main/java/demo/Big.java"],"function":"Big.big","reason":"..."} to "exceptions" in nitpicker.config.json.',
        worseAllowedForm: 'Put new code in a new function.',
        heldMessage:
          'Big.big: 51 lines (limit 50), allowed because base was {base}; any increase fails.',
      },
      anchor: { key: 'function:lines:text:d748da76f8f51980958aab0b' },
      location: { line: 2 },
    });
  });

  it('keeps the identity when the method moves or is re-indented, and changes it when edited', () => {
    const entry = method({ parameters: 4 });
    const identity = (source: string, shifted: Record<string, unknown> = {}) =>
      readWith([{ ...entry, ...shifted }], source)[0]?.identity;
    const original = identity(SOURCE);

    const moved = ['// moved', '', ...SOURCE.split('\n')].join('\n');
    expect(identity(moved, { start: 4, end: 6 })).toBe(original);
    expect(identity(SOURCE.replace('  int big', '      int big'))).toBe(original);
    expect(identity(SOURCE.replace('return a;', 'return a + 1;'))).not.toBe(original);
  });

  it('numbers methods of the same name in one file', () => {
    const second = method({ start: 6, end: 8, parameters: 5 });
    const source = [
      'class Big {',
      '  int big(int a) {',
      '    return a;',
      '  }',
      '',
      '  int big() {',
      '    return 1;',
      '  }',
      '}',
    ].join('\n');
    const identities = readWith([method({ parameters: 4 }), second], source).map((f) => f.identity);

    expect(identities[0]).toEqual('function:Big.big:occurrence:1:source:796ab01f9eb19cf455b6cda2');
    expect(identities[1]).toEqual('function:Big.big:occurrence:2:source:82386020526deefc6efbafdb');
  });
});

describe('Java structure findings of initializers and lambdas', () => {
  const SOURCE_WITH_LAMBDAS = [
    'class Big {',
    '  {',
    '    run();',
    '  }',
    '',
    '  {',
    '    run();',
    '  }',
    '',
    '  void big() {',
    '    Runnable a = () -> run();',
    '    Runnable a = () -> run();',
    '  }',
    '}',
    '',
  ].join('\n');
  const unit = (name: string, start: number, end: number, extra: Record<string, unknown> = {}) =>
    method({ name, start, end, statements: 16, ...extra });

  useStructureProject();

  it('numbers repeated initializer blocks and lambdas among those of the same text over the limit', () => {
    const entries = [
      unit('Big.<init>', 2, 4, { initializer: true }),
      unit('Big.<init>', 6, 8, { initializer: true }),
      unit('Big.big.<lambda>', 11, 11, { lambda: true }),
      unit('Big.big.<lambda>', 12, 12, { lambda: true }),
    ];

    expect(
      readWith(entries, SOURCE_WITH_LAMBDAS).map(({ symbol, identity }) => [symbol, identity]),
    ).toEqual([
      ['Big.<init>', 'function:Big.<init>:occurrence:1:source:ea0b918154f689e61ecb72d0'],
      ['Big.<init>', 'function:Big.<init>:occurrence:2:source:ea0b918154f689e61ecb72d0'],
      [
        'Big.big.<lambda>',
        'function:Big.big.<lambda>:occurrence:1:source:eb80ea9c97a18ee3b80f597f',
      ],
      [
        'Big.big.<lambda>',
        'function:Big.big.<lambda>:occurrence:2:source:eb80ea9c97a18ee3b80f597f',
      ],
    ]);
  });
});

describe('Java file limits', () => {
  const manifest = { sourceRoots: ['src/main/java'], testSourceRoots: ['src/test/java'] };

  function writeClasses(folder: string, count: number, text = 'class A {}\n') {
    mkdirSync(path.join(projectRoot, folder), { recursive: true });
    for (const index of Array.from({ length: count }, (_, position) => position)) {
      writeFileSync(path.join(projectRoot, folder, `C${String(index)}.java`), text);
    }
  }

  function rulePathsOf(policy: Record<string, unknown>) {
    return readJavaFileLimitFindings(projectRoot, { manifest, kotlin: false, policy }).map(
      ({ rule, path: findingPath }) => [rule, findingPath],
    );
  }

  function summary(findings: readonly JavaFinding[]) {
    return findings.map(({ rule, path: findingPath, identity, tool }) => [
      rule,
      findingPath,
      identity,
      tool,
    ]);
  }

  beforeEach(() => {
    projectRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-file-limits-'));
  });

  afterEach(() => {
    rmSync(projectRoot, { recursive: true, force: true });
  });

  it('counts main and test classes per package', () => {
    writeClasses('src/main/java/demo', 7);
    writeClasses('src/test/java/demo', 6);
    writeFileSync(path.join(projectRoot, 'src/main/java/demo/notes.txt'), 'not code\n');

    expect(summary(readJavaFileLimitFindings(projectRoot, { manifest, kotlin: false }))).toEqual([
      [RULE_IDS.folderFiles, 'src/main/java/demo', 'folder-files:source:7', 'structure'],
    ]);
  });

  it('limits Java lines to 100 characters, except string literals, and honours the exception', () => {
    writeClasses('src/main/java/demo', 1, `class A { ${'int a; '.repeat(40)}}\n`);
    writeClasses('src/test/java/demo', 1, `class T { String s = "${'t'.repeat(150)}"; }\n`);
    const found = rulePathsOf;

    expect(found({})).toEqual([[RULE_IDS.lineLength, 'src/main/java/demo/C0.java']]);
    expect(found({ exceptions: [{ rule: 'line-length-limit', paths: ['src/main/**'] }] })).toEqual(
      [],
    );
  });

  it('limits Java lines to the length the conventions choose', () => {
    writeClasses('src/main/java/demo', 1, `class A { ${'int a; '.repeat(14)}}\n`);
    const found = (conventions: Record<string, unknown>) =>
      readJavaFileLimitFindings(projectRoot, {
        manifest,
        kotlin: false,
        policy: { conventions },
      }).map(({ rule }) => rule);

    expect(found({})).toEqual([RULE_IDS.lineLength]);
    expect(found({ 'java.lineLength': '120' })).toEqual([]);
  });

  it('leaves pure forwarding methods out of the file line count', () => {
    const forwarder = (name: string, called = name) =>
      `  @Override\n  public void ${name}(int a) {\n    inner.${called}(a);\n  }\n`;
    const decorator = (body: string) => `class D implements Client {\n${body}}\n`;
    const folder = 'src/main/java/demo';
    writeClasses(folder, 1, decorator(forwarder('a') + forwarder('b')));
    writeFileSync(
      path.join(projectRoot, folder, 'Slip.java'),
      decorator(forwarder('a', 'b') + forwarder('b', 'a')),
    );

    expect(rulePathsOf({ thresholds: { fileLines: 6 } })).toEqual([
      [RULE_IDS.fileLines, 'src/main/java/demo/Slip.java'],
    ]);
  });

  it('applies the configured thresholds, exceptions and exclude globs', () => {
    writeClasses('src/main/java/demo', 3, 'a\nb\nc\n');
    writeClasses('src/main/java/gen', 3);
    writeClasses('src/test/java/demo', 3);

    const findings = readJavaFileLimitFindings(projectRoot, {
      manifest,
      kotlin: false,
      policy: {
        thresholds: { fileLines: 2, folderFiles: 2 },
        exceptions: [{ rule: 'folder-files-limit', paths: ['src/test/java/**'] }],
        exclude: ['src/main/java/gen/**'],
      },
    });

    expect(summary(findings).map(([rule, findingPath]) => [rule, findingPath])).toEqual([
      [RULE_IDS.fileLines, 'src/main/java/demo/C0.java'],
      [RULE_IDS.fileLines, 'src/main/java/demo/C1.java'],
      [RULE_IDS.fileLines, 'src/main/java/demo/C2.java'],
      [RULE_IDS.folderFiles, 'src/main/java/demo'],
    ]);
  });

  it('checks Kotlin and Java files of a Kotlin project and leaves line length to detekt', () => {
    const kotlinManifest = {
      ...manifest,
      kotlinSourceRoots: ['src/main/kotlin', 'src/main/java'],
      kotlinTestSourceRoots: ['src/test/kotlin'],
    };
    writeClasses('src/main/java/demo', 3);
    mkdirSync(path.join(projectRoot, 'src/main/kotlin/demo'), { recursive: true });
    mkdirSync(path.join(projectRoot, 'src/test/kotlin/demo'), { recursive: true });
    for (const name of ['A', 'B', 'C', 'D']) {
      writeFileSync(path.join(projectRoot, `src/main/kotlin/demo/${name}.kt`), 'class A\n');
      writeFileSync(path.join(projectRoot, `src/test/kotlin/demo/${name}Test.kt`), 'class T\n');
    }
    writeFileSync(
      path.join(projectRoot, 'src/main/kotlin/demo/Wide.kt'),
      `val wide = ${'1 + '.repeat(40)}1\n`,
    );
    writeFileSync(path.join(projectRoot, 'build.gradle.kts'), 'plugins {}\n');

    expect(
      summary(
        readJavaFileLimitFindings(projectRoot, {
          manifest: kotlinManifest,
          kotlin: true,
          policy: { thresholds: { folderFiles: 4 } },
        }),
      ).map(([rule, findingPath, identity]) => [rule, findingPath, identity]),
    ).toEqual([[RULE_IDS.folderFiles, 'src/main/kotlin/demo', 'folder-files:source:5']]);
  });

  it('fails a package more than 4 levels below the root package', () => {
    writeClasses('src/main/java/demo', 1);
    writeClasses('src/main/java/demo/a/b/c/d', 1);
    writeClasses('src/main/java/demo/a/b/c/d/e', 1);
    writeClasses('src/test/java/demo/a/b/c/d/e', 1);

    const found = (options: { readonly policy?: Record<string, unknown> }) =>
      summary(readJavaFileLimitFindings(projectRoot, { manifest, kotlin: false, ...options })).map(
        ([rule, findingPath, identity]) => [rule, findingPath, identity],
      );

    expect(found({})).toEqual([
      [RULE_IDS.folderDepth, 'src/main/java/demo/a/b/c/d/e', 'folder-depth:source:5'],
      [RULE_IDS.folderDepth, 'src/test/java/demo/a/b/c/d/e', 'folder-depth:test:5'],
    ]);
    expect(found({ policy: { thresholds: { folderDepth: 5 } } })).toEqual([]);
    expect(
      found({ policy: { exceptions: [{ rule: 'folder-depth-limit', paths: ['**/e/**'] }] } }),
    ).toEqual([]);
  });

  it('takes the root package from the base, so a new top-level package fails no legacy folder', () => {
    const baseRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-base-'));
    try {
      for (const folder of ['demo', 'demo/a/b/c/d']) {
        mkdirSync(path.join(baseRoot, 'src/main/java', folder), { recursive: true });
        writeFileSync(path.join(baseRoot, 'src/main/java', folder, 'A.java'), 'class A {}\n');
      }
      writeClasses('src/main/java/demo', 1);
      writeClasses('src/main/java/demo/a/b/c/d', 1);
      writeClasses('src/main/java/db/migration', 1);
      const found = rulePathsOf;

      expect(found({})).toEqual([[RULE_IDS.folderDepth, 'src/main/java/demo/a/b/c/d']]);
      expect(found({ baselineRoot: baseRoot })).toEqual([]);
    } finally {
      rmSync(baseRoot, { recursive: true, force: true });
    }
  });

  it('checks the packages of Kotlin sources the same way', () => {
    mkdirSync(path.join(projectRoot, 'src/main/kotlin/demo/a/b/c/d/e'), { recursive: true });
    writeFileSync(path.join(projectRoot, 'src/main/kotlin/demo/Top.kt'), 'class Top\n');
    writeFileSync(path.join(projectRoot, 'src/main/kotlin/demo/a/b/c/d/e/Deep.kt'), 'class Deep\n');

    expect(
      summary(
        readJavaFileLimitFindings(projectRoot, {
          manifest: { ...manifest, kotlinSourceRoots: ['src/main/kotlin'] },
          kotlin: true,
        }),
      ).map(([rule, findingPath]) => [rule, findingPath]),
    ).toEqual([[RULE_IDS.folderDepth, 'src/main/kotlin/demo/a/b/c/d/e']]);
  });

  it('skips generated roots under build/ and roots outside the project', () => {
    writeClasses('build/generated/src', 7);
    writeClasses('src/main/java/demo', 2);

    expect(
      readJavaFileLimitFindings(projectRoot, {
        manifest: {
          sourceRoots: ['build/generated/src', 'src/main/java', '..'],
          testSourceRoots: [],
        },
        kotlin: false,
      }),
    ).toEqual([]);
  });

  it('skips registered generated folders and Maven output outside build/generated', () => {
    const roots = ['target/generated-sources/api', 'src/generated/java', 'mybatis'];
    for (const root of [...roots, 'src/main/java/demo']) {
      writeClasses(root, 7);
    }
    mkdirSync(path.join(projectRoot, 'mybatis/com/demo/dal'), { recursive: true });
    writeFileSync(
      path.join(projectRoot, 'generatorConfig.xml'),
      '<javaModelGenerator targetPackage="com.demo.dal" targetProject="mybatis"/>',
    );
    for (const name of Array.from({ length: 7 }, (_, index) => `R${String(index)}`)) {
      writeFileSync(path.join(projectRoot, `mybatis/com/demo/dal/${name}.java`), 'class R {}\n');
    }

    const found = readJavaFileLimitFindings(projectRoot, {
      manifest: {
        sourceRoots: [...roots.slice(0, 2), 'mybatis/com', 'src/main/java'],
        testSourceRoots: [],
      },
      kotlin: false,
    });

    expect(found.map(({ path: findingPath }) => findingPath)).toEqual(['src/main/java/demo']);
  });

  it('skips source roots that do not exist', () => {
    expect(readJavaFileLimitFindings(projectRoot, { manifest, kotlin: false })).toEqual([]);
  });
});

describe('Java files measured in a Git checkout', () => {
  it('are those of the checkout, not ignored folders or nested checkouts', () => {
    const long = `class A { ${'int a; '.repeat(40)}}\n`;
    const root = gitCheckout(
      {
        'src/main/java/demo/A.java': long,
        'src/main/java/gen/G.java': long,
        ...nestedCheckout('src/main/java/agent', { 'X.java': long }),
      },
      ['src/main/java/gen/'],
    );

    const found = readJavaFileLimitFindings(root, {
      manifest: { sourceRoots: ['src/main/java'] },
      kotlin: false,
    });

    expect(found.map(({ path: file }) => file)).toEqual(['src/main/java/demo/A.java']);
  });
});

describe('source roots outside the project', () => {
  const made: string[] = [];

  afterEach(() => {
    for (const folder of made.splice(0)) {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  it('are no roots, though the project folder itself and a folder in it are', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-roots-'));
    made.push(root);

    expect(['.', '..', 'gone'].map((folder) => existingRoot(root, folder))).toEqual([
      true,
      false,
      false,
    ]);
  });

  it('have no long lines counted', () => {
    const outer = mkdtempSync(path.join(tmpdir(), 'nitpicker-outside-'));
    made.push(outer);
    mkdirSync(path.join(outer, 'app'));
    mkdirSync(path.join(outer, 'other'));
    writeFileSync(path.join(outer, 'other/Long.java'), `// ${'x'.repeat(200)}\n`);

    expect(
      readJavaFileLimitFindings(path.join(outer, 'app'), {
        manifest: { sourceRoots: ['../other'] },
        kotlin: false,
      }),
    ).toEqual([]);
  });
});
