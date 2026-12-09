import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { javaFiles } from './engine-passes.mts';
import { UNREAD_JAVA_RULE } from '../../../../../../shared/custom-rules/java-rows.mts';
import { customFindings, FILE_NOT_READ_RULE } from '../../../../../../shared/custom-rules/findings.mts';
import { problemOf } from './rule-list.mts';
import type { RuleHeader } from '../../../../../../shared/custom-rules/rule-headers.mts';

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const NO_EVAL: RuleHeader = {
  file: 'r/a.yaml',
  id: 'no-eval',
  language: 'typescript',
  severity: 'error',
  labels: ['security'],
};
const NO_DEBUGGER: RuleHeader = {
  file: 'r/b.yaml',
  id: 'no-debugger',
  language: 'typescript',
  severity: 'warning',
  labels: [],
};
const RULES: readonly RuleHeader[] = [NO_EVAL, NO_DEBUGGER];

function findingsOf(text: string, rows: Parameters<typeof customFindings>[1]['rows'], file = 'a.ts') {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-custom-findings-'));
  roots.push(root);
  writeFileSync(path.join(root, file), text);
  return customFindings('custom-rules', { root, rows, rules: RULES });
}

describe('custom rule findings', () => {
  it('maps rows to findings with the rule file severity and labels, and drops other rows', () => {
    const found = findingsOf('eval(x);\ndebugger;\n', [
      {
        file: 'a.ts',
        rule: 'custom/no-eval',
        line: 1,
        column: 1,
        message: 'm',
        end: { line: 1, column: 8 },
      },
      { file: 'a.ts', rule: 'custom/no-debugger', line: 2, column: 1, message: 'd' },
      { file: 'a.ts', rule: 'custom/unknown', line: 1, column: 1, message: 'p' },
    ]);

    expect(
      found.map(({ rule, classification, labels, location }) => ({
        rule,
        classification,
        labels,
        location,
      })),
    ).toEqual([
      {
        rule: 'custom/no-eval',
        classification: 'enforceable',
        labels: ['security'],
        location: { line: 1, column: 1, endLine: 1 },
      },
      {
        rule: 'custom/no-debugger',
        classification: 'descriptive',
        labels: undefined,
        location: { line: 2, column: 1 },
      },
    ]);
  });

  it('keeps the identity of code that moves to another line and tells different code apart', () => {
    const row = (line: number, end: { line: number; column: number }) => ({
      file: 'a.ts',
      rule: 'custom/no-eval',
      line,
      column: 1,
      message: 'm',
      end,
    });
    const [first] = findingsOf('eval(\n  a);\n', [row(1, { line: 2, column: 5 })]);
    const [moved] = findingsOf('\n\neval(\n    a);\n', [row(3, { line: 4, column: 7 })]);
    const [other] = findingsOf('eval(\n  b);\n', [row(1, { line: 2, column: 5 })]);

    expect(moved?.identity).toBe(first?.identity);
    expect(other?.identity).not.toBe(first?.identity);
  });

  it('tells the same code reported twice in one file apart', () => {
    const row = (line: number) => ({
      file: 'a.ts',
      rule: 'custom/no-eval',
      line,
      column: 1,
      message: 'm',
      end: { line, column: 8 },
    });
    const identities = findingsOf('eval(a)\neval(a)\n', [row(2), row(1)]).map((f) => f.identity);

    const [first = '', second] = identities;

    expect(second).toBe(`${first}#1`);
  });

  it('refuses a rule of a language the preset does not run, and a label that is not one', () => {
    const scripts = ['typescript', 'javascript'];
    expect(problemOf({ ...NO_DEBUGGER, language: 'java' }, scripts)).toBe(
      'r/b.yaml: rule no-debugger is a java rule, ' +
        'and this project runs TypeScript and JavaScript rules only',
    );
    expect(problemOf(NO_DEBUGGER, ['java'])).toBe(
      'r/b.yaml: rule no-debugger is a typescript rule, and this project runs Java rules only',
    );
    expect(problemOf({ ...NO_DEBUGGER, labels: ['speed'] }, scripts)).toMatch(
      /^r\/b\.yaml: label "speed" of rule no-debugger is none of \w.*$/u,
    );
    expect(problemOf(NO_EVAL, scripts)).toBeUndefined();
  });

  it('notes each file a rule could not read, once per file and rule', () => {
    const notes = findingsOf('eval(x);\n', [
      { file: 'a.ts', rule: UNREAD_JAVA_RULE, line: 1, column: 1, message: 'the parser gave up' },
      { file: 'a.ts', rule: UNREAD_JAVA_RULE, line: 1, column: 1, message: 'the parser gave up' },
      { file: 'B.java', rule: '!custom/no-eval', line: 0, column: 0, message: 'no such function' },
    ]);

    expect(
      notes.map(({ rule, path: file, classification, message }) => [
        rule,
        file,
        classification,
        message,
      ]),
    ).toEqual([
      [
        FILE_NOT_READ_RULE,
        'a.ts',
        'descriptive',
        'The custom rules did not run on this file (the parser gave up); the other files were checked.',
      ],
      [
        FILE_NOT_READ_RULE,
        'B.java',
        'descriptive',
        'custom/no-eval did not run on this file (no such function); the other files were checked.',
      ],
    ]);
  });

  it('keeps the identity of a Java row with an end when only the rest of its line changes', () => {
    const row = {
      file: 'A.java',
      rule: 'custom/no-eval',
      line: 1,
      column: 3,
      message: 'm',
      end: { line: 1, column: 10 },
    };
    const [first] = findingsOf('  eval(a);\n', [row], 'A.java');
    const [commented] = findingsOf('  eval(a); // later\n', [row], 'A.java');

    expect(commented?.identity).toBe(first?.identity);
  });

  it('keeps the identity of a Java row spanning lines when the lines after its first change', () => {
    const row = {
      file: 'A.java',
      rule: 'custom/no-eval',
      line: 1,
      column: 1,
      message: 'm',
      end: { line: 3, column: 2 },
    };
    const [first] = findingsOf('class A {\n  a = 1;\n}\n', [row], 'A.java');
    const [edited] = findingsOf('class A {\n  b = 2;\n}\n', [row], 'A.java');
    const [renamed] = findingsOf('class B {\n  a = 1;\n}\n', [row], 'A.java');

    expect(edited?.identity).toBe(first?.identity);
    expect(renamed?.identity).not.toBe(first?.identity);
  });

  it('gives a row with no end the identity of the rest of its line', () => {
    const row = (line: number) => ({
      file: 'a.ts',
      rule: 'custom/no-eval',
      line,
      column: 3,
      message: 'm',
    });
    const [first] = findingsOf('  eval(a);\n', [row(1)]);
    const [moved] = findingsOf('\n  eval(a);\n', [row(2)]);
    const [other] = findingsOf('  eval(b);\n', [row(1)]);

    expect(moved?.identity).toBe(first?.identity);
    expect(other?.identity).not.toBe(first?.identity);
  });

  it('reads rows pointing past the end of the file as empty text', () => {
    const row = {
      file: 'a.ts',
      rule: 'custom/no-eval',
      line: 5,
      column: 1,
      message: 'm',
    };
    const found = findingsOf('eval(x);\n', [
      row,
      { ...row, line: 6, end: { line: 6, column: 3 } },
      { ...row, line: 7, end: { line: 9, column: 3 } },
    ]);

    expect(found.map(({ identity }) => identity)).toEqual([
      'code:e3b0c44298fc1c14',
      'code:e3b0c44298fc1c14#1',
      'code:e3b0c44298fc1c14#2',
    ]);
  });

  it('refuses rows of files outside the project', () => {
    expect(() =>
      findingsOf('eval(x);\n', [
        { file: '../a.ts', rule: 'custom/no-eval', line: 1, column: 1, message: 'm' },
      ]),
    ).toThrow(/^the engine reported \.\.\/a\.ts, which is outside the project /u);
  });

  it('lists Java sources in build-named packages but not build output above src', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-custom-java-'));
    roots.push(root);
    const files = [
      'src/main/java/com/acme/build/Builder.java',
      'src/main/java/app/App.java',
      'build/generated/Gen.java',
      'target/classes/Out.java',
      'node_modules/x/src/Y.java',
      '.idea/Z.java',
    ];
    for (const file of files) {
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      writeFileSync(path.join(root, file), 'class A {}\n');
    }
    expect(javaFiles(root)).toEqual([
      'src/main/java/app/App.java',
      'src/main/java/com/acme/build/Builder.java',
    ]);
  });
});
