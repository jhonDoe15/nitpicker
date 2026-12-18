import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { readLayout } from '../../../../preset/head-policy.mts';
import { messageAt } from '../test-support/reports.mts';
import { withoutTypedFalsePositives } from './typed-reports.mts';

const runTypedChecks =
  vi.fn<typeof import('../../../typed-engine/typed-checks.mts').runTypedChecks>();
const layout = vi.fn<typeof readLayout>();

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'typed-questions-')));
writeFileSync(path.join(root, 'tsconfig.json'), '{}');
mkdirSync(path.join(root, 'bare'));
mkdirSync(path.join(root, 'folder', 'tsconfig.json'), { recursive: true });
mkdirSync(path.join(root, 'custom'));
writeFileSync(path.join(root, 'custom', 'tsc.json'), '{}');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const AWAIT = '@typescript-eslint/require-await';
const TITLE = 'Title must be a string';
const REPORT_TYPES = 'report-types';

type Expected = {
  readonly ask: string;
  readonly target: string;
  readonly member?: string;
  readonly call?: { readonly text: string; readonly index: number };
};

type Case = {
  readonly name: string;
  readonly source: string;
  readonly ruleId: string;
  readonly needle: string;
  readonly text?: string;
  readonly expected?: Expected;
};

const CALLEE = 'declare function run(a: number, make: () => unknown): void;\n';
const TEST_FN = 'declare function test(title: unknown, run: () => void): void;\n';

const CASES: readonly Case[] = [
  {
    name: 'an arrow function',
    source: 'export const f = async () => 1;\n',
    ruleId: AWAIT,
    needle: 'async () => 1',
    expected: { ask: 'promise-context', target: 'async () => 1' },
  },
  {
    name: 'a function expression passed to a call',
    source: `${CALLEE}run(1, async function () { return 1; });\n`,
    ruleId: AWAIT,
    needle: 'async function () { return 1; }',
    expected: {
      ask: 'promise-context',
      target: 'async function () { return 1; }',
      call: { text: 'run(1, async function () { return 1; })', index: 1 },
    },
  },
  {
    name: 'a parenthesized arrow passed to a call',
    source: `${CALLEE}run(1, ((async () => 1)));\n`,
    ruleId: AWAIT,
    needle: 'async () => 1',
    expected: {
      ask: 'promise-context',
      target: 'async () => 1',
      call: { text: 'run(1, ((async () => 1)))', index: 1 },
    },
  },
  {
    name: 'an arrow passed to a constructor',
    source: 'new Promise<void>(async () => {});\n',
    ruleId: AWAIT,
    needle: 'async () => {}',
    expected: {
      ask: 'promise-context',
      target: 'async () => {}',
      call: { text: 'new Promise<void>(async () => {})', index: 0 },
    },
  },
  {
    name: 'a function that is the callee of a constructor without arguments',
    source: 'new (async function () { return 1; });\n',
    ruleId: AWAIT,
    needle: 'async function () { return 1; }',
    expected: { ask: 'promise-context', target: 'async function () { return 1; }' },
  },
  {
    name: 'a function that is invoked at once',
    source: '(async () => 1)();\n',
    ruleId: AWAIT,
    needle: 'async () => 1',
    expected: { ask: 'promise-context', target: 'async () => 1' },
  },
  {
    name: 'a report inside the body of an arrow function',
    source: 'export const g = async () => { const inner = 1; return inner; };\n',
    ruleId: AWAIT,
    needle: 'inner = 1',
    expected: {
      ask: 'promise-context',
      target: 'async () => { const inner = 1; return inner; }',
    },
  },
  {
    name: 'a method of an object literal',
    source: 'export const o = { async named() { return 1; } };\n',
    ruleId: AWAIT,
    needle: 'async named() { return 1; }',
    expected: {
      ask: 'promise-context',
      target: '{ async named() { return 1; } }',
      member: 'named',
    },
  },
  {
    name: 'a method of a class',
    source: 'export class A { async m() { return 1; } }\n',
    ruleId: AWAIT,
    needle: 'async m() { return 1; }',
  },
  {
    name: 'a method of an object literal with a computed name',
    source: "export const o = { async ['m']() { return 1; } };\n",
    ruleId: AWAIT,
    needle: "async ['m']() { return 1; }",
  },
  {
    name: 'a function declaration',
    source: 'export async function plain() { return 1; }\n',
    ruleId: AWAIT,
    needle: 'async function plain() { return 1; }',
  },
  {
    name: 'a report outside every function',
    source: 'export const top = 1;\n',
    ruleId: AWAIT,
    needle: 'top',
  },
  {
    name: 'a title argument',
    source: `${TEST_FN}test(someName, () => {});\n`,
    ruleId: 'jest/valid-title',
    needle: 'someName',
    text: TITLE,
    expected: { ask: 'string-type', target: 'someName' },
  },
  {
    name: 'a part of a title argument',
    source: `${TEST_FN}test(cases.name, () => {});\n`,
    ruleId: 'vitest/valid-title',
    needle: 'name',
    text: `${TITLE}, but got number`,
    expected: { ask: 'string-type', target: 'cases.name' },
  },
  {
    name: 'a title report with another text',
    source: `${TEST_FN}test(someName, () => {});\n`,
    ruleId: 'jest/valid-title',
    needle: 'someName',
    text: 'Title should not be empty',
  },
  {
    name: 'a title report outside a call',
    source: 'export const lone = 1;\n',
    ruleId: 'jest/valid-title',
    needle: 'lone',
    text: TITLE,
  },
  {
    name: 'a title report on a later argument',
    source: `${TEST_FN}test('t', laterArgument);\n`,
    ruleId: 'jest/valid-title',
    needle: 'laterArgument',
    text: TITLE,
  },
];

function located(source: string, text: string): { start: number; end: number } {
  const start = source.indexOf(text);
  return { start, end: start + text.length };
}

function questionFor({ source, expected }: Case): unknown[] {
  if (expected === undefined) {
    return [];
  }
  const { ask, target, member, call } = expected;
  return [
    {
      file: path.join(root, 'subject.ts'),
      ...located(source, target),
      ask,
      ...(member === undefined ? {} : { member }),
      ...(call === undefined ? {} : { call: { ...located(source, call.text), index: call.index } }),
    },
  ];
}

function resultFor(file: string, source: string, messages: readonly unknown[]): unknown[] {
  writeFileSync(path.join(root, file), source);
  return [{ filePath: path.join(root, file), messages }];
}

function reported(subject: Case): unknown[] {
  const message = messageAt(subject.source, subject.ruleId, { needle: subject.needle });
  return resultFor('subject.ts', subject.source, [{ ...message, message: subject.text ?? 'x' }]);
}

function lastRequest(): unknown {
  return runTypedChecks.mock.calls.at(-1)?.[0];
}

function questionsAsked(): unknown {
  return fieldOf(fieldOf(fieldOf(lastRequest(), 'inputs'), REPORT_TYPES), 'questions');
}

function answer(answers: unknown): void {
  runTypedChecks.mockReturnValue({
    checks: { [REPORT_TYPES]: { answers } },
    report: undefined,
  });
}

function filtered(value: unknown, projectRoot = root): unknown {
  return withoutTypedFalsePositives(value, {
    projectRoot,
    environment: {},
    check: runTypedChecks,
    layout,
  });
}

const AWAITING = 'export const f = async () => 1;\n';

function awaitingResult(folder = ''): { value: unknown[]; message: unknown } {
  const message = { ...messageAt(AWAITING, AWAIT, { needle: 'async () => 1' }), message: 'x' };
  return { value: resultFor(path.join(folder, 'awaiting.ts'), AWAITING, [message]), message };
}

beforeEach(() => {
  runTypedChecks.mockReset();
  layout.mockReset();
  layout.mockImplementation(() => readLayout({}));
});

const ASKING = CASES.filter(({ expected }) => expected !== undefined);
const SILENT = CASES.filter(({ expected }) => expected === undefined);

describe('questions put to the typed engine', () => {
  it.each(ASKING)('for $name', (subject) => {
    answer([true]);
    const kept = filtered(reported(subject));

    expect(runTypedChecks.mock.calls.length).toBe(1);
    expect(questionsAsked()).toEqual(questionFor(subject));
    expect(kept).toEqual([{ filePath: path.join(root, 'subject.ts'), messages: [] }]);
  });

  it.each(SILENT)('none for $name', (subject) => {
    answer([true]);
    const value = reported(subject);

    expect(filtered(value)).toBe(value);
    expect(runTypedChecks.mock.calls.length).toBe(0);
  });
});

describe('answers of the typed engine', () => {
  it('returns a value that is not a list of results as it is', () => {
    expect(filtered('plain')).toBe('plain');
  });

  it('keeps the reports the engine does not answer true for', () => {
    answer([false]);
    const { value } = awaitingResult();
    expect(filtered(value)).toBe(value);
  });

  it.each([undefined, 'yes', { 0: true }])('keeps every report for the answers %j', (answers) => {
    answer(answers);
    const { value } = awaitingResult();
    expect(filtered(value)).toBe(value);
  });

  it('keeps every report when the engine is unavailable', () => {
    runTypedChecks.mockReturnValue({ unavailable: 'no engine binary' });
    const { value } = awaitingResult();
    expect(filtered(value)).toBe(value);
  });

  it('asks only about the messages that can be answered and keeps the others', () => {
    answer([true]);
    const { message } = awaitingResult();
    const file = path.join(root, 'awaiting.ts');
    const unanswered = [
      'stray',
      { ruleId: 3 },
      { ruleId: AWAIT, message: 5, line: 1, column: 1 },
      { ruleId: AWAIT, message: 'x', column: 1 },
      { ruleId: AWAIT, message: 'x', line: 1 },
      { ruleId: 'no-console', message: 'x', line: 1, column: 1 },
    ];
    const results = [
      'stray',
      { filePath: 5, messages: [message] },
      { filePath: file, messages: 'none' },
      { filePath: file, messages: [{ ruleId: 'no-console', line: 1, column: 1 }] },
      { filePath: file, messages: [...unanswered, message] },
    ];
    expect(filtered(results)).toEqual([
      ...results.slice(0, 4),
      { filePath: file, messages: unanswered },
    ]);
    expect(questionsAsked()).toEqual([
      { file, ...located(AWAITING, 'async () => 1'), ask: 'promise-context' },
    ]);
  });
});

describe('the project configuration', () => {
  it.each([
    ['is missing', 'bare'],
    ['is a folder', 'folder'],
  ])('asks nothing when the configuration %s', (_, folder) => {
    answer([true]);
    const { value } = awaitingResult(folder);
    expect(filtered(value, path.join(root, folder))).toBe(value);
    expect(runTypedChecks.mock.calls).toEqual([]);
  });

  it('asks nothing when the layout names a configuration outside the project', () => {
    layout.mockReturnValue({ ...readLayout({}), typescriptProject: '../tsconfig.json' });
    answer([true]);
    const { value } = awaitingResult('custom');
    expect(filtered(value, path.join(root, 'custom'))).toBe(value);
    expect(runTypedChecks.mock.calls).toEqual([]);
  });

  it('uses the tsconfig of the project folder by default', () => {
    answer([false]);
    filtered(awaitingResult().value);
    expect(fieldOf(lastRequest(), 'project')).toBe(path.join(root, 'tsconfig.json'));
  });

  it('uses the configuration the layout names', () => {
    const actual = readLayout({});
    layout.mockReturnValue({ ...actual, typescriptProject: 'tsc.json' });
    answer([false]);
    filtered(awaitingResult('custom').value, path.join(root, 'custom'));
    expect(fieldOf(lastRequest(), 'project')).toBe(path.join(root, 'custom', 'tsc.json'));
  });
});
