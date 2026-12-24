import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { resultSignals } from '../check.mts';
import type { LintMessage } from '../lint/policy-lint.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-signals-'));
const filePath = path.join(root, 'src/sample.ts');

beforeAll(() => {
  mkdirSync(path.dirname(filePath), { recursive: true });
  writeFileSync(filePath, 'const first = one +\n  two;\nconst second = 2;\n');
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const base = { ruleId: 'sample/rule', message: 'Problem.', severity: 2, line: 1, column: 7 };

function signalsFor(...messages: LintMessage[]) {
  return resultSignals(root, { filePath, messages });
}

describe('the signals of one linted file', () => {
  it.each([
    ['the range the message covers', { endLine: 2, endColumn: 6 }, 'first = one + two'],
    ['the rest of the first line when the message has no end', {}, 'first = one +'],
    ['the whole lines when the message has no end column', { endLine: 2 }, 'first = one + two;'],
  ])('takes %s as the source', (_name, range, source) => {
    expect(signalsFor({ ...base, ...range })).toEqual([
      { file: 'src/sample.ts', rule: 'sample/rule', source, message: 'Problem.' },
    ]);
  });

  it('has an empty source for a message past the last line', () => {
    expect(signalsFor({ ...base, line: 40, endColumn: 3 })).toEqual([
      { file: 'src/sample.ts', rule: 'sample/rule', source: '', message: 'Problem.' },
    ]);
  });

  it('reports only that the file could not be parsed when one message is fatal', () => {
    expect(signalsFor(base, { ...base, fatal: true, message: 'Unexpected token.' })).toEqual([
      {
        file: 'src/sample.ts',
        rule: 'unparsed-file',
        source: 'Unexpected token.',
        message:
          'coding-standards could not parse src/sample.ts (Unexpected token.), ' +
          'so it did not check this file; the other files were checked.',
        unparsed: true,
      },
    ]);
  });

  it('fails on a message that no rule produced', () => {
    expect(() => signalsFor({ ...base, ruleId: undefined })).toThrow(new Error('Problem.'));
  });
});
