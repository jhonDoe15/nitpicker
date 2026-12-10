import { describe, expect, it } from 'vitest';
import { disableIntervals } from './disable-directives.mts';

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

  it('close a range at the matching enable and report it from the enable comment', () => {
    const text = '/* eslint-disable a */\nfoo();\n/* eslint-enable a */\n';
    const [interval] = disableIntervals(text, 'a.ts');

    expect(text.slice(interval?.commentSpan.start, interval?.commentSpan.end)).toBe(
      '/* eslint-enable a */',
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
});
