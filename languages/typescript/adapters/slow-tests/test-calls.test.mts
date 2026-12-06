import { describe, expect, it } from 'vitest';
import { testCallsOf } from './test-calls.mts';
import { firstOf } from '../eslint/test-support/finding-comparison.mts';

const SOURCE = `describe('checkout', () => {
  it('pays', () => {});
  it.each([[1, 2]])('adds %i and %i', (a, b) => {});
  describe.each(cases)('plan $name', () => {
    test(\`row \${n}\`, () => {});
  });
  it(title, () => {});
  it.skip('skipped', () => {});
});
`;

describe('test calls of a source file', () => {
  it('lists each test with its title pattern, text, line and whether only the file can tell an edit', () => {
    expect(
      testCallsOf('a.test.ts', SOURCE).map(({ key, dynamic, fileLevel, text, line }) => ({
        key,
        dynamic,
        fileLevel,
        text,
        line,
      })),
    ).toEqual([
      {
        key: 'checkout pays',
        dynamic: false,
        fileLevel: false,
        text: "it('pays', () => { })",
        line: 2,
      },
      {
        key: 'checkout adds .* and .*',
        dynamic: false,
        fileLevel: true,
        text: "it.each([[1, 2]])('adds %i and %i', (a, b) => { })",
        line: 3,
      },
      {
        key: 'checkout plan .* row .*',
        dynamic: false,
        fileLevel: true,
        text: `test(\`row \${n}\`, () => { })`,
        line: 5,
      },
      { key: 'checkout .*', dynamic: true, fileLevel: true, text: 'it(title, () => { })', line: 7 },
      {
        key: 'checkout skipped',
        dynamic: false,
        fileLevel: false,
        text: "it.skip('skipped', () => { })",
        line: 8,
      },
    ]);
  });

  it('reads a call the same whatever its formatting', () => {
    const wrapped = "it('pays', () => {\n  run(\n    a,\n    b,\n  );\n});\n";
    const compact = "it('pays', () => { run(a, b); });\n";
    expect(firstOf(testCallsOf('a.test.ts', wrapped)).text).toBe(
      firstOf(testCallsOf('a.test.ts', compact)).text,
    );
  });

  it('knows the table form of Vitest 3 and the focused and skipped spellings', () => {
    const source = "test.for([1])('n %i', () => {});\nfit('f', () => {});\nxtest('x', () => {});\n";
    expect(testCallsOf('a.test.ts', source).map(({ key, fileLevel }) => [key, fileLevel])).toEqual([
      ['n .*', true],
      ['f', false],
      ['x', false],
    ]);
  });

  it('matches the full names the runners report, also for table and dynamic titles', () => {
    const matchers = testCallsOf('a.test.ts', SOURCE).map(({ matcher }) => matcher);
    const names = [
      'checkout pays',
      'checkout adds 1 and 2',
      'checkout plan x row 3',
      'checkout any',
    ];
    expect(names.map((name) => matchers.map((matcher) => matcher.test(name)))).toEqual([
      [true, false, false, true, false],
      [false, true, false, true, false],
      [false, false, true, true, false],
      [false, false, false, true, false],
    ]);
  });

  it('ignores calls that are not tests and joins concatenated titles', () => {
    const source = "expect(1).toBe(1);\nit('a ' + name + ' b', () => {});\n";
    expect(testCallsOf('a.test.ts', source).map(({ key, line }) => [key, line])).toEqual([
      ['a .* b', 2],
    ]);
  });

  it('reads tagged-template tables, parenthesised titles and a title-less call, and skips callees that are not names', () => {
    const source =
      "it.each`a | b`('adds $a and $b', () => {});\nit(('wrapped'), () => {});\nit();\n(make())('ignored', () => {});\n";
    expect(
      testCallsOf('a.test.ts', source).map(({ key, fileLevel, line }) => [key, fileLevel, line]),
    ).toEqual([
      ['adds .* and .*', true, 1],
      ['wrapped', false, 2],
      ['.*', true, 3],
    ]);
  });
});
