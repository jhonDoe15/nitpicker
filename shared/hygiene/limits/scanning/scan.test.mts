import { describe, expect, it } from 'vitest';
import { parseArguments, topLevelText } from './scan.mts';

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

describe('the text of a body outside its nested braces', () => {
  it.each([
    ['int a; void b() { c("}"); d(); }\nint e;', 'int a; void b() {              }\nint e;'],
    ['on({ a: 1 }) { b }', 'on({ a: 1 }) {   }'],
    ['a = "{"; b { "x', 'a = "{"; b {   '],
  ])('of %j is %j', (body, masked) => {
    expect(topLevelText(body)).toBe(masked);
  });
});
