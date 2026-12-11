import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { EngineFinding } from '../../../../../../shared/engine/engine-rows.mts';
import { eslintShapedResults } from '../../oxlint-diagnostics.mts';
import { oxlintBinary } from '../../oxlint-process.mts';
import { diagnosticsOf, type LintMessage } from '../../plan/oxlint-shapes.mts';
import { removedAfterAll } from '../../test-support/engine-stub.mts';
import { createProject } from '../../test-support/oxlint-project.mts';
import { replayedMessages } from './replayed-messages.mts';
import { fieldOf, parseJson } from '../../../../../../shared/values/readers.mts';

const RULES = ['first', 'second'];

const PROBE = `import { readFileSync } from 'node:fs';
import path from 'node:path';
const rows = JSON.parse(readFileSync(new URL('./rows.json', import.meta.url), 'utf8'));
function rule(name) {
  return { create(context) { return { Program() {
    const file = path.relative(context.cwd, context.filename);
    for (const row of rows.filter((each) => each.file === file && each.rule === 'nitpicker/' + name)) {
      const start = { line: row.line, column: row.column - 1 };
      const end = row.end && { line: row.end.line, column: row.end.column - 1 };
      context.report({ message: row.message, loc: end ? { start, end } : start });
    }
  } }; } };
}
export default { meta: { name: 'js-nitpicker' }, rules: { first: rule('first'), second: rule('second') } };
`;

const SOURCES: Readonly<Record<string, string>> = {
  'next-line.ts': [
    '// eslint-disable-next-line js-nitpicker/first, no-debugger -- reason',
    'debugger; foo();',
    '/* eslint-disable-next-line */',
    'bar();',
    '',
  ].join('\n'),
  'same-line.ts':
    'foo(); // eslint-disable-line js-nitpicker/second\nbar(); /* eslint-disable-line */\n',
  'ranges.ts': [
    '/* eslint-disable js-nitpicker/first, js-nitpicker/second */',
    'foo();',
    '/* eslint-enable js-nitpicker/first */',
    'bar();',
    '/* eslint-disable */',
    'baz();',
    '/* eslint-enable */',
    'debugger;',
    '',
  ].join('\n'),
  'text.ts':
    '﻿const s = "héllo \u{1F600}";\r\n// eslint-disable-next-line js-nitpicker/first\r\nfoo(s);\r\n',
  'generic.ts': [
    'export const f = <T>(x: T) => x;',
    '// eslint-disable-next-line js-nitpicker/first',
    'foo();',
    'export const a = <unknown>f; // eslint-disable-line js-nitpicker/second',
    '',
  ].join('\n'),
  'view.tsx': 'export const v = <div>// eslint-disable-line js-nitpicker/first\n</div>;\n',
  'unused.ts': '// eslint-disable-next-line js-nitpicker/first, js-nitpicker/second\nfoo();\n',
};

const ROWS: readonly EngineFinding[] = [
  { file: 'next-line.ts', rule: 'nitpicker/first', line: 2, column: 12, message: 'one' },
  {
    file: 'next-line.ts',
    rule: 'nitpicker/first',
    line: 1,
    column: 1,
    message: 'spans into the line',
    end: { line: 2, column: 5 },
  },
  {
    file: 'next-line.ts',
    rule: 'nitpicker/second',
    line: 4,
    column: 1,
    message: 'two',
    end: { line: 4, column: 7 },
  },
  { file: 'same-line.ts', rule: 'nitpicker/second', line: 1, column: 1, message: 'three' },
  { file: 'same-line.ts', rule: 'nitpicker/first', line: 2, column: 1, message: 'four' },
  { file: 'ranges.ts', rule: 'nitpicker/first', line: 2, column: 1, message: 'five' },
  { file: 'ranges.ts', rule: 'nitpicker/first', line: 4, column: 1, message: 'six' },
  { file: 'ranges.ts', rule: 'nitpicker/second', line: 4, column: 1, message: 'seven' },
  {
    file: 'ranges.ts',
    rule: 'nitpicker/first',
    line: 6,
    column: 1,
    message: 'eight',
    end: { line: 6, column: 6 },
  },
  { file: 'ranges.ts', rule: 'nitpicker/first', line: 8, column: 1, message: 'nine' },
  { file: 'ranges.ts', rule: 'nitpicker/first', line: 8, column: 1, message: 'nine again' },
  {
    file: 'text.ts',
    rule: 'nitpicker/first',
    line: 1,
    column: 12,
    message: 'ten',
    end: { line: 1, column: 20 },
  },
  { file: 'text.ts', rule: 'nitpicker/first', line: 3, column: 1, message: 'eleven' },
  { file: 'generic.ts', rule: 'nitpicker/first', line: 3, column: 1, message: 'thirteen' },
  { file: 'generic.ts', rule: 'nitpicker/second', line: 4, column: 8, message: 'fourteen' },
  { file: 'view.tsx', rule: 'nitpicker/first', line: 1, column: 8, message: 'fifteen' },
  { file: 'unused.ts', rule: 'nitpicker/second', line: 2, column: 1, message: 'twelve' },
];

const FILES = Object.keys(SOURCES);

const NAMING = {
  ruleNames: new Map([
    ['eslint/no-debugger', 'no-debugger'],
    ...RULES.map((rule): [string, string] => [`js-nitpicker/${rule}`, `nitpicker/${rule}`]),
  ]),
  messageIdOf: () => undefined,
  ruleMessages: {},
  neutralized: new Map(),
};

const root = createProject('nitpicker-node-replay-', SOURCES);
removedAfterAll(root);
writeFileSync(path.join(root, 'probe.mjs'), PROBE);
writeFileSync(path.join(root, 'rows.json'), JSON.stringify(ROWS));

function lint(probe: boolean): ReturnType<typeof eslintShapedResults> {
  const pluginRules = probe
    ? RULES.map((rule): [string, string] => [`js-nitpicker/${rule}`, 'error'])
    : [];
  const rules: Record<string, string> = {
    'eslint/no-debugger': 'error',
    ...Object.fromEntries(pluginRules),
  };
  const config = path.join(root, probe ? 'probe.json' : 'plain.json');
  writeFileSync(
    config,
    JSON.stringify({ plugins: [], jsPlugins: probe ? ['./probe.mjs'] : [], categories: {}, rules }),
  );
  const arguments_ = [
    '--config',
    config,
    '--format',
    'json',
    '--no-ignore',
    '--disable-nested-config',
  ];
  let output: string;
  try {
    output = execFileSync(
      oxlintBinary(),
      [...arguments_, '--report-unused-disable-directives', ...FILES],
      {
        cwd: root,
        encoding: 'utf8',
        timeout: 60_000,
      },
    );
  } catch (error) {
    output = String(fieldOf(error, 'stdout'));
  }
  return eslintShapedResults(root, diagnosticsOf(parseJson(output)), {
    naming: NAMING,
    listed: FILES,
  });
}

function lines(file: string, messages: readonly LintMessage[]): string[] {
  return messages
    .map(({ line, column, endLine, endColumn, ruleId, message, severity }) =>
      JSON.stringify([file, line, column, endLine, endColumn, ruleId ?? null, message, severity]),
    )
    .sort();
}

describe.skipIf(process.platform === 'win32')('rows replayed in Node', () => {
  it('match what oxlint reports when its plugin host replays them', () => {
    const plain = lint(false);
    const replayed = FILES.flatMap((file) => {
      const bytes = readFileSync(path.join(root, file));
      const reported = plain
        .filter(({ filePath }) => filePath === file)
        .flatMap(({ messages }) => messages);
      const rows = ROWS.filter((row) => row.file === file);
      const naming = { oxlintName: (rule: string) => `js-${rule}`, messageIdOf: () => undefined };
      const source = { file, bytes, text: bytes.toString('utf8') };
      return lines(file, replayedMessages(source, { rows, reported, naming }));
    });
    const expected = lint(true).flatMap(({ filePath, messages }) => lines(filePath, messages));

    expect(replayed.toSorted()).toEqual(expected.toSorted());
    expect(replayed.filter((line) => line.includes('Unused eslint-disable'))).toHaveLength(3);
  });
});

function replayedOf(text: string, rows: readonly EngineFinding[]): LintMessage[] {
  const bytes = Buffer.from(text);
  const naming = { oxlintName: (rule: string) => rule, messageIdOf: () => undefined };
  return replayedMessages({ file: 'a.ts', bytes, text }, { rows, reported: [], naming });
}

const ROW: EngineFinding = { file: 'a.ts', rule: 'x', line: 2, column: 1, message: 'found' };

describe('rows replayed for a single source', () => {
  it('report a row in a file that has no directive comment', () => {
    expect(replayedOf('a;\nfoo();\n', [ROW]).map(({ line, column }) => [line, column])).toEqual([
      [2, 1],
    ]);
  });

  it('honour a directive that only names oxlint', () => {
    expect(replayedOf('// oxlint-disable-next-line x\nfoo();\n', [ROW])).toEqual([]);
  });

  it('drop rows that start or end outside the file', () => {
    const outside = [
      { ...ROW, line: 9 },
      { ...ROW, end: { line: 9, column: 1 } },
    ];

    expect(replayedOf('a;\nfoo();\n', outside)).toEqual([]);
  });
});
