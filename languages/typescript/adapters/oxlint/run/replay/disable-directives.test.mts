import { describe, expect, it } from 'vitest';
import { type DisableInterval, disableIntervals } from './disable-directives.mts';
import { directiveChunks, suppressing, unusedDirectives } from './disable-usage.mts';

function rulesOf(text: string): (string | undefined)[] {
  return disableIntervals(text, 'a.ts').map(({ rule }) => rule);
}

describe('disable intervals', () => {
  it('read the rule list up to a description', () => {
    expect(rulesOf('// eslint-disable-next-line a, b c -- not d\nx;\n')).toEqual(['c', 'b', 'a']);
    expect(rulesOf('// eslint-disable-next-line a - why\nx;\n')).toEqual(['a']);
  });

  it('cover the line after a next-line directive, up to its line break', () => {
    const text = '// eslint-disable-next-line\r\nfoo();\r\nbar();\n';

    expect(
      disableIntervals(text, 'a.ts').map(({ start, stop }) => text.slice(start, stop)),
    ).toEqual(['\r\nfoo();']);
  });

  it('cover the line before a same-line directive', () => {
    const text = 'a;\nfoo(); // eslint-disable-line x\n';

    expect(
      disableIntervals(text, 'a.ts').map(({ start, stop }) => text.slice(start, stop)),
    ).toEqual(['foo(); //']);
  });

  it('close a range at the matching enable and report it from the disable comment', () => {
    const text = '/* eslint-disable a */\nfoo();\n/* eslint-enable a */\n';
    const [interval] = disableIntervals(text, 'a.ts');

    expect(text.slice(interval?.commentSpan.start, interval?.commentSpan.end)).toBe(
      '/* eslint-disable a */',
    );
    expect(text.slice(interval?.nameSpan?.start, interval?.nameSpan?.end)).toBe('a');
  });

  it('run a lone disable to the end of the file', () => {
    const text = 'x;\n/* eslint-disable */\nfoo();\n';

    expect(disableIntervals(text, 'a.ts').map(({ stop, rule }) => [stop, rule])).toEqual([
      [text.length, undefined],
    ]);
  });

  it('ignore directives nitpicker hid from oxlint and words that only start like one', () => {
    expect(rulesOf('// ﻿eslint-disable-next-line a\n// eslint-disable-linex\n')).toEqual([]);
    expect(rulesOf('const s = "// eslint-disable-line a";\n')).toEqual([]);
  });

  it('stop a next-line range at the end of the file when no line follows', () => {
    const bare = '// eslint-disable-next-line';
    const lastLine = '// eslint-disable-next-line\nfoo();';

    expect(disableIntervals(bare, 'a.ts').map(({ start, stop }) => [start, stop])).toEqual([
      [bare.length, bare.length],
    ]);
    expect(
      disableIntervals(lastLine, 'a.ts').map(({ start, stop }) => lastLine.slice(start, stop)),
    ).toEqual(['\nfoo();']);
  });

  it('ignore comments that are blank or name no directive', () => {
    expect(rulesOf('/*   */\n/*\u2003*/\n// eslint-foo a\n// oxlint-enablex a\n')).toEqual([]);
  });

  it('ignore an enable for a rule that was never disabled', () => {
    expect(rulesOf('/* eslint-enable a */\n')).toEqual([]);
  });

  it('keep the first disable of a rule that is disabled twice', () => {
    const text = '/* eslint-disable a */\n/* eslint-disable a */\nfoo();\n';

    expect(disableIntervals(text, 'a.ts').map(({ start, rule }) => [start, rule])).toEqual([
      [20, 'a'],
    ]);
  });
});

function intervalOf(
  rule: string | undefined,
  span: DisableInterval['commentSpan'],
): DisableInterval {
  return {
    start: 0,
    stop: 100,
    prefix: 'eslint',
    rule,
    nameSpan: undefined,
    commentSpan: span,
    nextLine: false,
  };
}

const FIRST_COMMENT = { start: 0, end: 10 };
const SECOND_COMMENT = { start: 20, end: 30 };
const WHERE = { start: 40, end: 50 };

describe('disable usage', () => {
  it('matches a directive for every rule, a full rule name, or a rule without its plugin', () => {
    const intervals = [
      intervalOf(undefined, FIRST_COMMENT),
      intervalOf('plugin/rule', FIRST_COMMENT),
      intervalOf('rule', FIRST_COMMENT),
    ];

    expect(suppressing(intervals, { ruleName: 'plugin/rule', span: WHERE })).toEqual([0, 1]);
    expect(suppressing(intervals, { ruleName: 'rule', span: WHERE })).toEqual([0, 1, 2]);
    expect(suppressing(intervals, { ruleName: 'other/rule', span: WHERE })).toEqual([0]);
  });

  it('groups consecutive intervals of one comment', () => {
    const intervals = [
      intervalOf('a', FIRST_COMMENT),
      intervalOf('b', FIRST_COMMENT),
      intervalOf('c', SECOND_COMMENT),
    ];

    expect(directiveChunks(intervals)).toEqual([[0, 1], [2]]);
  });

  it('names the unused rules of a partly used comment, or all when it has no rule', () => {
    const named = { ...intervalOf('a', FIRST_COMMENT), nameSpan: { start: 3, end: 4 } };
    const intervals = [
      named,
      intervalOf(undefined, SECOND_COMMENT),
      intervalOf('b', FIRST_COMMENT),
    ];
    const [first, second] = unusedDirectives(intervals, [0, 1, 2], new Set([2]));

    expect(first).toEqual({
      message: 'Unused eslint-disable directive (no problems were reported from a).',
      span: { start: 3, end: 4 },
    });
    expect(second).toEqual({
      message: 'Unused eslint-disable directive (no problems were reported from all).',
      span: SECOND_COMMENT,
    });
  });

  it('reports one message for a comment none of whose rules were used', () => {
    const intervals = [intervalOf('a', FIRST_COMMENT), intervalOf('b', FIRST_COMMENT)];

    expect(unusedDirectives(intervals, [0, 1], new Set())).toEqual([
      {
        message: 'Unused eslint-disable directive (no problems were reported).',
        span: FIRST_COMMENT,
      },
    ]);
    expect(unusedDirectives(intervals, [0, 1], new Set([0, 1]))).toEqual([]);
  });

  it('refuses a chunk that points past the intervals', () => {
    expect(() => unusedDirectives([], [3], new Set())).toThrow('No disable directive at 3');
  });
});
