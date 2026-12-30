import { format } from 'prettier';
import { describe, expect, it } from 'vitest';
import { differsOnlyInJoinedUnions } from './joined-unions.mts';

const WIDTH = 40;
const HEAD = 'export type SomewhatLongName =';
const SPLIT = `${HEAD}\n  | 'first'\n  | 'second';\n`;
const JOINED = `${HEAD}\n  'first' | 'second';\n`;

function isOnlyJoined(text: string, split: string): boolean {
  return differsOnlyInJoinedUnions({ text, split, width: WIDTH });
}

describe('a script that differs from its oxfmt print only in unions on one line', () => {
  it('is formatted as Prettier prints it', async () => {
    const options = { parser: 'typescript', singleQuote: true, printWidth: WIDTH };

    await expect(format(SPLIT, options)).resolves.toBe(JOINED);
    expect(isOnlyJoined(JOINED, SPLIT)).toBe(true);
    expect(isOnlyJoined(SPLIT, SPLIT)).toBe(true);
  });

  it.each([
    ['fits on the line before', "type A =\n  'a' | 'b';\n", "type A =\n  | 'a'\n  | 'b';\n"],
    [
      'is wider than the limit',
      `${HEAD}\n  '${'a'.repeat(20)}' | '${'b'.repeat(20)}';\n`,
      `${HEAD}\n  | '${'a'.repeat(20)}'\n  | '${'b'.repeat(20)}';\n`,
    ],
    [
      'ends in a member of several lines',
      `${HEAD}\n  'first' | {\n      a: 1;\n    };\n`,
      `${HEAD}\n  | 'first'\n  | {\n      a: 1;\n    };\n`,
    ],
    [
      'holds a comment',
      `${HEAD}\n  'first' /* a */ | 'second';\n`,
      `${HEAD}\n  | 'first' /* a */\n  | 'second';\n`,
    ],
    [
      'holds wide characters',
      `${HEAD}\n  'first' | '\u{6F22}';\n`,
      `${HEAD}\n  | 'first'\n  | '\u{6F22}';\n`,
    ],
  ])('is left to Prettier when the union %s', (_name, text, split) => {
    expect(isOnlyJoined(text, split)).toBe(false);
  });

  it('is left to Prettier when anything else differs', () => {
    expect(isOnlyJoined(`${JOINED}const a = 1\n`, `${SPLIT}const a = 1;\n`)).toBe(false);
    expect(isOnlyJoined(JOINED, `${SPLIT}const a = 1;\n`)).toBe(false);
  });
});
