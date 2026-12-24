import { describe, expect, it } from 'vitest';
import { espreeFrom, scriptTolerantParser } from './script-parser.mts';

describe('the script tolerant parser', () => {
  it('passes on a parse error when it is given no file path', () => {
    expect(() => scriptTolerantParser.parseForESLint('const = ;')).toThrow(
      'Variable declaration expected.',
    );
  });

  it('refuses a parser module without a parse function', () => {
    expect(() => espreeFrom({})).toThrow(
      new TypeError('espree, the parser ESLint ships, has no parse function'),
    );
  });
});
