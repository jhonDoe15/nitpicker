import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import * as tsParser from '@typescript-eslint/parser';
import { Linter, type Rule } from 'eslint';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { replayEngineFindingsFrom } from '../../../../../shared/engine/engine-findings-file.mts';
import { replayedByEngine } from './engine-replay.mts';
import { writeReplay } from './replay-file.mts';
import { offerOf, offeredOf } from './replay-fixes.mts';

const SOURCE = '﻿const value = 1; // 😀 note\nlet other = value;\n';
const COMMENT = SOURCE.indexOf('//') - 1;
const LET = SOURCE.indexOf('let') - 1;

const rule: Rule.RuleModule = {
  meta: {
    fixable: 'code',
    hasSuggestions: true,
    messages: { swap: 'Write {{name}} as {{count}} consts', remove: 'Remove it' },
  },
  create: (context) => ({
    Program() {
      context.report({
        loc: { line: 1, column: COMMENT },
        message: 'comment',
        fix: (fixer) => fixer.removeRange([COMMENT - 1, COMMENT + 10]),
      });
      context.report({
        loc: { line: 2, column: 0 },
        message: 'let',
        fix: (fixer) => [
          fixer.replaceTextRange([LET + 12, LET + 17], 'v'),
          fixer.replaceTextRange([LET, LET + 3], 'const'),
        ],
        suggest: [
          {
            messageId: 'swap',
            data: { name: 'other', count: 1 },
            fix: (fixer) => fixer.replaceTextRange([LET, LET + 3], 'const'),
          },
          { messageId: 'remove', fix: (fixer) => fixer.removeRange([LET, LET + 19]) },
        ],
      });
    },
  }),
};

let folder: string;

beforeAll(() => {
  folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-replay-fixes-'));
  const file = path.join(folder, 'replay.jsonl');
  writeReplay(file, {
    file: ['a.ts'],
    ownFile: ['a.ts'],
    rule: ['fixing'],
    typedFile: [],
    typedRule: [],
    finding: [
      [
        'a.ts',
        'fixing',
        1,
        COMMENT + 1,
        'comment',
        null,
        null,
        null,
        [COMMENT - 1, COMMENT + 10, ''],
      ],
      [
        'a.ts',
        'fixing',
        2,
        1,
        'let',
        null,
        null,
        null,
        [LET, LET + 17, 'const other = v'],
        [
          ['swap', [LET, LET + 3, 'const'], { name: 'other', count: 1 }],
          ['remove', [LET, LET + 19, ''], null],
        ],
      ],
    ],
  });
  replayEngineFindingsFrom(file);
});

afterAll(() => {
  replayEngineFindingsFrom(undefined);
  rmSync(folder, { recursive: true, force: true });
});

function linted(file: string) {
  const config: Linter.Config[] = [
    {
      files: ['**/*.ts'],
      languageOptions: { parser: tsParser },
      plugins: { replay: { rules: { rule: replayedByEngine('fixing', rule) } } },
      rules: { 'replay/rule': 'error' },
    },
  ];
  const linter = new Linter({ cwd: folder });
  return linter.verify(SOURCE, config, path.join(folder, file));
}

describe('fixes replayed from the engine', () => {
  it('hands ESLint the fix and suggestions the rule itself gives', () => {
    const replayed = linted('a.ts');
    expect(replayed).toEqual(linted('own.ts'));
    expect(replayed.map(({ fix }) => fix)).toEqual([
      { range: [COMMENT - 1, COMMENT + 10], text: '' },
      { range: [LET, LET + 17], text: 'const other = v' },
    ]);
    expect(replayed[1]?.suggestions?.map(({ desc }) => desc)).toEqual([
      'Write other as 1 consts',
      'Remove it',
    ]);
  });

  it('reads only well-formed cells', () => {
    expect(
      offeredOf(
        [1, 'two', ''],
        [
          ['id', [1, 2]],
          [3, [1, 2, '']],
          ['ok', [1, 2, 'x'], [1]],
        ],
      ),
    ).toEqual({
      fix: undefined,
      suggest: [{ messageId: 'ok', edit: { range: [1, 2], text: 'x' }, data: undefined }],
    });
  });

  it('offers a suggestion described by its text when it has no message id', () => {
    const offered = offeredOf(undefined, [['', [1, 2, 'x'], { desc: 'Use x' }]]);
    const [suggestion] = offerOf(offered).suggest ?? [];
    expect({ ...suggestion, fix: typeof suggestion?.fix }).toEqual({
      desc: 'Use x',
      fix: 'function',
    });
  });
});
