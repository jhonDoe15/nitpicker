import { describe, expect, it } from 'vitest';
import { espreeFrom, scriptTolerantParser } from './script-parser.mts';

describe('the script tolerant parser', () => {
  it('passes on a parse error when it is given no file path', () => {
    expect(() => scriptTolerantParser.parseForESLint('const = ;')).toThrow(
      'Variable declaration expected.',
    );
  });

  it('parses a sloppy script the TypeScript parser refuses, but no module', () => {
    const code = 'var mode = 0777;';

    expect(scriptTolerantParser.parseForESLint(code, { filePath: 'a.js' })).toHaveProperty(
      'ast.sourceType',
      'script',
    );
    expect(() => scriptTolerantParser.parseForESLint(code, { filePath: 'a.ts' })).toThrow('Octal');
  });

  it('refuses a parser module without a parse function', () => {
    expect(() => espreeFrom({})).toThrow(
      new TypeError('espree, the parser ESLint ships, has no parse function'),
    );
  });
});
