import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { exceptionHint } from '../../../shared/rules/exceptions.mts';

const anyText: unknown = expect.any(String);
import { parseAnalyzerReport } from '../../../core/diff/comparison/finding-schema.mts';
import { fieldOf, fieldsOf, listOf } from '../../../shared/values/readers.mts';
import { parseLintWarnings, readLintFindings } from './javac-lint.mts';
import { compare, type GuardFinding } from './test-support/guard-compare.mts';
import { createGuardProjects, javaClass, newLines } from './test-support/guard-project.mts';

const guardProjects = createGuardProjects();

const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const REPORT = `Picked up JAVA_TOOL_OPTIONS: -Dhttps.proxyHost=127.0.0.1
src/main/java/demo/Raw.java:9: warning: [rawtypes] found raw type: List
  List rawList() {
  ^
  missing type arguments for generic class List<E>
src/main/java/demo/Raw.java:16: warning: [unchecked] unchecked cast
    return (T) o;
               ^
  required: T
src/main/java/demo/Raw.java:19: warning: [rawtypes] found raw type: Map
src/main/java/demo/Raw.java:21: warning: [rawtypes] found raw type: Map
src/main/java/demo/Old.java:4: warning: [deprecation] exec(String) in Runtime has been deprecated
src/main/java/demo/Old.java:5: warning: [removal] finalize() in Object has been deprecated and marked for removal
build/generated/Gen.java:1: warning: [unchecked] unchecked cast
3 warnings
`;

function project(files: readonly string[]): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-lint-'));
  roots.push(root);
  mkdirSync(path.join(root, 'build/nitpicker'), { recursive: true });
  writeFileSync(path.join(root, 'build/nitpicker/javac-lint.txt'), REPORT);
  for (const file of files) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), '');
  }
  return root;
}

const ADVICE: Record<string, string> = {
  'dep-ann': 'Add @Deprecated to the declaration with the @deprecated Javadoc tag.',
  strictfp: 'Remove the redundant strictfp modifier.',
  synchronization: 'Synchronize on a dedicated lock object instead of a value-based instance.',
  rawtypes: 'Add the type arguments, as in List<String>.',
  unchecked:
    'Use a typed API, a checked conversion or a generic method instead of the unchecked operation.',
  deprecation: "Call the replacement named in the API's Javadoc.",
  removal: "Call the replacement named in the API's Javadoc; this API is going to be removed.",
};

function lintFinding(rule: string, [file, line, text]: [string, number, string]): object {
  return {
    tool: 'javac',
    rule,
    path: `src/main/java/demo/${file}`,
    identity: anyText,
    classification: 'enforceable',
    location: { line },
    message: `${text}. ${ADVICE[rule] ?? ''}`,
  };
}

const PROJECT_FINDINGS = [
  lintFinding('rawtypes', ['Raw.java', 9, 'found raw type: List']),
  lintFinding('unchecked', ['Raw.java', 16, 'unchecked cast']),
  lintFinding('rawtypes', ['Raw.java', 19, 'found raw type: Map']),
  lintFinding('rawtypes', ['Raw.java', 21, 'found raw type: Map']),
  lintFinding('deprecation', ['Old.java', 4, 'exec(String) in Runtime has been deprecated']),
  lintFinding('removal', [
    'Old.java',
    5,
    'finalize() in Object has been deprecated and marked for removal',
  ]),
];

describe('parseLintWarnings', () => {
  it('reads the file, line, lint category and text of each warning and skips the noise', () => {
    expect(parseLintWarnings(REPORT)).toEqual([
      {
        file: 'src/main/java/demo/Raw.java',
        line: 9,
        rule: 'rawtypes',
        text: 'found raw type: List',
      },
      { file: 'src/main/java/demo/Raw.java', line: 16, rule: 'unchecked', text: 'unchecked cast' },
      {
        file: 'src/main/java/demo/Raw.java',
        line: 19,
        rule: 'rawtypes',
        text: 'found raw type: Map',
      },
      {
        file: 'src/main/java/demo/Raw.java',
        line: 21,
        rule: 'rawtypes',
        text: 'found raw type: Map',
      },
      {
        file: 'src/main/java/demo/Old.java',
        line: 4,
        rule: 'deprecation',
        text: 'exec(String) in Runtime has been deprecated',
      },
      {
        file: 'src/main/java/demo/Old.java',
        line: 5,
        rule: 'removal',
        text: 'finalize() in Object has been deprecated and marked for removal',
      },
      { file: 'build/generated/Gen.java', line: 1, rule: 'unchecked', text: 'unchecked cast' },
    ]);
  });
});

function reportedFindings(findings: readonly unknown[]): unknown {
  const parsed: unknown = parseAnalyzerReport({ findings }, 'java');
  return fieldOf(parsed, 'findings');
}

function newFindingsOf(
  baseFindings: readonly GuardFinding[],
  headFindings: readonly GuardFinding[],
): unknown[] {
  const compared = compare({
    baseFindings,
    headFindings,
    baseToHeadRenames: new Map(),
    touchedCode: undefined,
    unknownOnBase: undefined,
  });
  return [...listOf(compared['newFindings'])];
}

function classificationsOf(
  baseFindings: readonly GuardFinding[],
  headFindings: readonly GuardFinding[],
): unknown[] {
  return newFindingsOf(baseFindings, headFindings).map((finding) =>
    fieldOf(finding, 'classification'),
  );
}

function withoutRoute(findings: unknown): object[] {
  return listOf(findings).map((finding) =>
    Object.fromEntries(
      Object.entries(fieldsOf(finding)).filter(
        ([key]) => key !== 'exception' && key !== 'exceptionList',
      ),
    ),
  );
}

describe('readLintFindings', () => {
  it('keeps default javac warnings with category-specific advice', () => {
    const file = 'src/main/java/demo/Default.java';
    const root = project([file]);
    const reports = path.join(root, 'build/nitpicker');
    writeFileSync(
      path.join(reports, 'javac-lint.txt'),
      [
        `${file}:4: warning: [dep-ann] deprecated item is not annotated with @Deprecated`,
        `${file}:7: warning: [strictfp] strictfp is not required`,
        `${file}:9: warning: [synchronization] attempt to synchronize on a value-based class`,
      ].join('\r\n'),
    );
    expect(readLintFindings(reports, { projectRoot: root })).toEqual([
      lintFinding('dep-ann', [
        'Default.java',
        4,
        'deprecated item is not annotated with @Deprecated',
      ]),
      lintFinding('strictfp', ['Default.java', 7, 'strictfp is not required']),
      lintFinding('synchronization', [
        'Default.java',
        9,
        'attempt to synchronize on a value-based class',
      ]),
    ]);
  });

  const files = ['src/main/java/demo/Raw.java', 'src/main/java/demo/Old.java'];

  it('turns each project warning into an enforceable javac finding that names the form', () => {
    const root = project(files);

    const findings = readLintFindings(path.join(root, 'build/nitpicker'), { projectRoot: root });

    expect(findings).toEqual(PROJECT_FINDINGS);
    expect(() => reportedFindings(findings)).not.toThrow();
  });

  it('keeps a repeated message apart without using the line number', () => {
    const root = project(files);

    const findings = readLintFindings(path.join(root, 'build/nitpicker'), { projectRoot: root });

    const maps = findings.filter((finding) => finding.message.startsWith('found raw type: Map'));
    expect(maps.map((finding) => finding.identity.endsWith('#2'))).toEqual([false, true]);
  });

  it('skips warnings in files that are not part of the project and a missing report', () => {
    const root = project([]);

    expect(readLintFindings(path.join(root, 'build/nitpicker'), { projectRoot: root })).toEqual([]);
    expect(readLintFindings(path.join(root, 'nothing'), { projectRoot: root })).toEqual([]);
  });

  it('turns a failed lint compile into one descriptive notice instead of a tool error', () => {
    const root = project([]);
    const reports = path.join(root, 'nothing');
    mkdirSync(reports);
    writeFileSync(
      path.join(reports, 'javac-lint-failed.txt'),
      'Picked up JAVA_TOOL_OPTIONS: -Dx=y\nsrc/main/java/demo/A.java:3: error: cannot find symbol\n1 error\n',
    );

    const findings = readLintFindings(reports, {
      projectRoot: root,
      sourceRoots: ['src/main/java', 'src/main/generated'],
    });

    expect(findings).toEqual([
      {
        tool: 'javac',
        rule: 'lint-not-run',
        path: '.',
        identity: 'lint-not-run',
        classification: 'descriptive',
        toolNotRun: true,
        notRunScope: ['src/main/java', 'src/main/generated'],
        message:
          'No javac lint report from the lint compile (src/main/java/demo/A.java:3: error: cannot find symbol), ' +
          'so raw types, unchecked operations, deprecated calls and redundant casts were not checked. ' +
          'Fix what that compile reports (the main sources, the compile class path and Lombok). ' +
          exceptionHint('javac/lint-not-run', '**'),
      },
    ]);
    expect(() => parseAnalyzerReport({ findings }, 'java')).not.toThrow();
  });

  it('reads the test lint report and a failed test lint compile beside the main report', () => {
    const root = project(['src/test/java/demo/RawTest.java']);
    const reports = path.join(root, 'build/nitpicker');
    writeFileSync(path.join(reports, 'javac-lint.txt'), '');
    writeFileSync(
      path.join(reports, 'javac-lint-test.txt'),
      'src/test/java/demo/RawTest.java:4: warning: [unchecked] unchecked cast\n',
    );
    const tested = readLintFindings(reports, { projectRoot: root, testRoots: ['src/test/java'] });
    rmSync(path.join(reports, 'javac-lint-test.txt'));
    writeFileSync(
      path.join(reports, 'javac-lint-test-failed.txt'),
      'src/test/java/demo/RawTest.java:2: error: cannot find symbol\n',
    );
    const failed = readLintFindings(reports, { projectRoot: root, testRoots: ['src/test/java'] });

    expect(tested).toEqual([
      {
        ...lintFinding('unchecked', ['RawTest.java', 4, 'unchecked cast']),
        path: 'src/test/java/demo/RawTest.java',
      },
    ]);
    expect(failed).toEqual([
      {
        tool: 'javac',
        rule: 'lint-not-run',
        path: '.',
        identity: 'test-lint-not-run',
        classification: 'descriptive',
        toolNotRun: true,
        notRunScope: ['src/test/java'],
        message:
          'No javac lint report from the lint compile (src/test/java/demo/RawTest.java:2: error: cannot find symbol), ' +
          'so raw types, unchecked operations, removed calls and redundant casts were not checked. ' +
          'Fix what that compile reports (the test sources, the test compile class path and Lombok). ' +
          exceptionHint('javac/lint-not-run', '**'),
      },
    ]);
  });

  it('reads the warnings of the test sets that compiled next to the notice of one that did not', () => {
    const root = project(['src/test/java/demo/RawTest.java']);
    const reports = path.join(root, 'build/nitpicker');
    writeFileSync(
      path.join(reports, 'javac-lint-test.txt'),
      'src/test/java/demo/RawTest.java:4: warning: [unchecked] unchecked cast\n',
    );
    writeFileSync(path.join(reports, 'javac-lint-test-failed.txt'), 'B.java:2: error: boom\n');

    expect(readLintFindings(reports, { projectRoot: root }).map(({ rule }) => rule)).toEqual([
      'unchecked',
      'lint-not-run',
    ]);
  });

  it('scopes the notice of a module without source roots to the module folder', () => {
    const root = project([]);
    const reports = path.join(root, 'nothing');
    mkdirSync(reports);
    writeFileSync(path.join(reports, 'javac-lint-failed.txt'), 'A.java:3: error: boom\n');

    const findings = readLintFindings(reports, {
      projectRoot: root,
      sourceRoots: [],
      module: { moduleDir: 'app' },
    });

    expect(findings.map(({ notRunScope }) => notRunScope)).toEqual([['app']]);
    expect(withoutRoute(reportedFindings(findings))).toEqual(findings);
  });

  it('keeps comparing the project when the failed module compiles only sources outside it', () => {
    const head = project(['src/main/java/demo/Raw.java']);
    const base = project([]);
    const baseReports = path.join(base, 'failed');
    mkdirSync(baseReports);
    writeFileSync(path.join(baseReports, 'javac-lint-failed.txt'), 'A.java:3: error: boom\n');
    const baseFindings = readLintFindings(baseReports, {
      projectRoot: base,
      sourceRoots: ['../../x/src/main/java'],
      module: { moduleDir: '', modulePath: 'platform' },
    });
    const headFindings = readLintFindings(path.join(head, 'build/nitpicker'), {
      projectRoot: head,
    });

    expect(baseFindings.map(({ toolNotRun, notRunScope }) => [toolNotRun, notRunScope])).toEqual([
      [undefined, undefined],
    ]);
    expect(withoutRoute(reportedFindings(baseFindings))).toEqual(baseFindings);
    expect(classificationsOf(baseFindings, headFindings)).toEqual([
      'enforceable',
      'enforceable',
      'enforceable',
      'enforceable',
    ]);
  });

  it('reports head warnings as descriptive when the base lint compile failed', () => {
    const head = project(['src/main/java/demo/Raw.java']);
    const base = project([]);
    const baseReports = path.join(base, 'failed');
    mkdirSync(baseReports);
    writeFileSync(path.join(baseReports, 'javac-lint-failed.txt'), 'A.java:3: error: boom\n');
    const headFindings = readLintFindings(path.join(head, 'build/nitpicker'), {
      projectRoot: head,
    });
    const uncompared = newFindingsOf(
      readLintFindings(baseReports, { projectRoot: base }),
      headFindings,
    );

    expect(uncompared).toEqual(
      [2, 3, 0, 1]
        .map((index) => fieldsOf(PROJECT_FINDINGS[index]))
        .map((finding) => ({
          ...finding,
          classification: 'descriptive',
          message: `${String(finding['message'])} Not enforced: no base javac report shows whether the change added it.`,
        })),
    );
    expect(classificationsOf([], headFindings)).toEqual([
      'enforceable',
      'enforceable',
      'enforceable',
      'enforceable',
    ]);
  });

  it('relaxes only the warnings under the source roots of the module whose base lint failed', () => {
    const head = project(['src/main/java/demo/Raw.java']);
    const base = project([]);
    const baseReports = path.join(base, 'failed');
    mkdirSync(baseReports);
    writeFileSync(path.join(baseReports, 'javac-lint-failed.txt'), 'A.java:3: error: boom\n');
    const headFindings = readLintFindings(path.join(head, 'build/nitpicker'), {
      projectRoot: head,
    });
    function classifications(sourceRoots: string[]): unknown[] {
      return classificationsOf(
        readLintFindings(baseReports, { projectRoot: base, sourceRoots }),
        headFindings,
      );
    }

    expect(classifications(['legacy/src/main/java'])).toEqual([
      'enforceable',
      'enforceable',
      'enforceable',
      'enforceable',
    ]);
    expect(classifications([''])).toEqual([
      'descriptive',
      'descriptive',
      'descriptive',
      'descriptive',
    ]);
  });
});

describe('javac identities', () => {
  afterEach(() => {
    guardProjects.remove();
  });

  const MAPS = javaClass('class A {', ['java.util.Map first;', 'java.util.Map second;']);
  const MAPS_ADDED = javaClass('class A {', [
    'java.util.Map added;',
    'java.util.Map first;',
    'java.util.Map second;',
  ]);

  function lintFindings(files: Record<string, string>): ReturnType<typeof readLintFindings> {
    const root = guardProjects.project(files);
    return readLintFindings(path.join(root, 'reports'), { projectRoot: root });
  }

  function rawMap(file: string, lines: number[]): string[] {
    return lines.map((line) => `${file}:${String(line)}: warning: [rawtypes] found raw type: Map`);
  }

  it('keeps the javac warnings of a file moved to another package', () => {
    const base = lintFindings({
      'src/main/java/demo/A.java': MAPS,
      'reports/javac-lint.txt': rawMap('src/main/java/demo/A.java', [3, 4]).join('\n'),
    });
    const head = lintFindings({
      'src/main/java/moved/A.java': MAPS.replace('package demo;', 'package moved;'),
      'reports/javac-lint.txt': rawMap('src/main/java/moved/A.java', [3, 4]).join('\n'),
    });

    expect(
      newLines(base, head, new Map([['src/main/java/demo/A.java', 'src/main/java/moved/A.java']])),
    ).toEqual([]);
  });

  it('reports the javac warning of an added line, not of a legacy line with the same message', () => {
    const base = lintFindings({
      'src/main/java/demo/A.java': MAPS,
      'reports/javac-lint.txt': rawMap('src/main/java/demo/A.java', [3, 4]).join('\n'),
    });
    const head = lintFindings({
      'src/main/java/demo/A.java': MAPS_ADDED,
      'reports/javac-lint.txt': rawMap('src/main/java/demo/A.java', [3, 4, 5]).join('\n'),
    });

    expect(newLines(base, head)).toEqual([['src/main/java/demo/A.java', 3]]);
  });
});

describe('javac lint reports with less than the usual detail', () => {
  it('gives general advice for a lint category it has none for', () => {
    const root = project([]);
    writeFileSync(
      path.join(root, 'build/nitpicker/javac-lint.txt'),
      'src/main/java/demo/A.java:1: warning: [serial] no serialVersionUID\n',
    );
    mkdirSync(path.join(root, 'src/main/java/demo'), { recursive: true });
    writeFileSync(path.join(root, 'src/main/java/demo/A.java'), 'class A {}\n');

    const findings = readLintFindings(path.join(root, 'build/nitpicker'), {
      projectRoot: root,
      sourceRoots: ['src/main/java'],
      testRoots: [],
    });

    expect(findings.map((finding) => finding.message)).toEqual([
      'no serialVersionUID. Fix the warning.',
    ]);
  });
});

describe('a failed lint compile that reports no error line', () => {
  it('says that javac exited with an error', () => {
    const root = project([]);
    const reports = path.join(root, 'failed');
    mkdirSync(reports);
    writeFileSync(path.join(reports, 'javac-lint-failed.txt'), 'compiler crashed\n');

    const notRun = readLintFindings(reports, {
      projectRoot: root,
      sourceRoots: ['src/main/java'],
    }).filter((finding) => finding.rule === 'lint-not-run');

    expect(notRun).toHaveLength(1);
    expect(notRun[0]?.message).toBe(
      'No javac lint report from the lint compile (javac exited with an error), so raw types, ' +
        'unchecked operations, deprecated calls and redundant casts were not checked. Fix what ' +
        'that compile reports (the main sources, the compile class path and Lombok). If this is ' +
        String.raw`intended, add {"rule":"javac/lint-not-run","paths":["\\*\\*"],"reason":"..."} ` +
        'to "exceptions" in nitpicker.config.json.',
    );
  });
});
