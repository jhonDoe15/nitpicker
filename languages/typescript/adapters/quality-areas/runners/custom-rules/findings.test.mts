import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { customFindings } from './findings.mts';
import { problemOf, type RuleHeader } from './rule-list.mts';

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

function findingsOf(text: string, rows: Parameters<typeof customFindings>[1]['rows']) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-custom-findings-'));
  roots.push(root);
  writeFileSync(path.join(root, 'a.ts'), text);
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
      { file: 'a.ts', rule: '!parse', line: 1, column: 1, message: 'p' },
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

  it('refuses a rule for a language the run has no files of, and a label that is not one', () => {
    expect(problemOf({ ...NO_DEBUGGER, language: 'java' })).toBe(
      'r/b.yaml: rule no-debugger is a java rule, ' +
        'and this project runs TypeScript and JavaScript rules only',
    );
    expect(problemOf({ ...NO_DEBUGGER, labels: ['speed'] })).toMatch(
      /^r\/b\.yaml: label "speed" of rule no-debugger is none of \w.*$/u,
    );
    expect(problemOf(NO_EVAL)).toBeUndefined();
  });
});
