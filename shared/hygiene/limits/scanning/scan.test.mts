import { describe, expect, it } from 'vitest';
import { parseArguments } from './scan.mts';

describe('annotation and call arguments', () => {
  it('reads named and positional literals of every kind', () => {
    const parsed = parseArguments(
      String.raw`max = 5, on: true, off = false, type = Foo.class, rule = /a+/i, note = LIMIT, "x\\d", 'y'`,
    );

    expect(parsed).toStrictEqual({
      named: new Map<string, unknown>([
        ['max', 5],
        ['on', true],
        ['off', false],
        ['type', undefined],
        ['rule', 'a+'],
        ['note', undefined],
      ]),
      positional: [String.raw`x\d`, 'y'],
    });
  });

  it('keeps the backslashes of raw Python strings', () => {
    expect(parseArguments(String.raw`r"\d+", r'\w'`).positional).toStrictEqual([
      String.raw`\d+`,
      String.raw`\w`,
    ]);
  });
});
