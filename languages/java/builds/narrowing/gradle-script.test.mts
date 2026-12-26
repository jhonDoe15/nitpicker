import { describe, expect, it } from 'vitest';
import { gradleStatements, gradleTokens, withoutGradleComments } from './gradle-script.mts';

const DOLLAR = '$';

describe('gradleStatements', () => {
  it('pairs each statement with the headers of the blocks around it', () => {
    const script =
      "sourceSets {\n  main {\n    java { srcDirs = ['a'] }\n  }\n}\ntest { exclude '**/Slow*' }\n";

    expect(gradleStatements(script)).toEqual([
      { path: ['sourceSets', 'main', 'java'], text: "srcDirs = ['a']" },
      { path: ['test'], text: "exclude '**/Slow*'" },
    ]);
  });

  it('keeps a list or a trailing-comma argument list on several lines as one statement', () => {
    const script =
      "test {\n  exclude '**/A*',\n          '**/B*'\n  srcDirs = [\n    'x',\n    'y'\n  ]\n}\n";

    expect(gradleStatements(script).map(({ text }) => text)).toEqual([
      "exclude '**/A*', '**/B*'",
      "srcDirs = [ 'x', 'y' ]",
    ]);
  });

  it('drops comments and leaves braces and comment markers inside strings alone', () => {
    const script = `// test { exclude 'gone' }\n/* sourceSets { } */\ntest {\n  systemProperty 'url', 'http://x/{y}' // note\n  exclude "${DOLLAR}{'${DOLLAR}'}{a}/**"\n}\n`;

    expect(gradleStatements(script)).toEqual([
      { path: ['test'], text: "systemProperty 'url', 'http://x/{y}'" },
      { path: ['test'], text: `exclude "${DOLLAR}{'${DOLLAR}'}{a}/**"` },
    ]);
  });
});

describe('gradleTokens on Groovy slashy strings', () => {
  it.each([
    ['a quote', String.raw`/'([^']+)'/`],
    ['an escaped slash and a brace', String.raw`/a\/\d{3}/`],
    ['a trailing backslash', String.raw`/'a\\/`],
    ['a comment marker', String.raw`/https?:\/\/x/`],
    ['an interpolated division', `/${DOLLAR}{a / b}'/`],
    ['a dollar that opens no expression', `/x'${DOLLAR}/`],
    [
      'dollar-slashy text on two lines',
      `${DOLLAR}/a/b\n '${DOLLAR}${DOLLAR} ${DOLLAR}/ ${DOLLAR}{c}/${DOLLAR}`,
    ],
  ])('keeps %s inside one token', (_name, literal) => {
    expect(gradleTokens(`x = ${literal}\n`)).toEqual(['x', ' ', '=', ' ', literal, '\n']);
  });

  it.each(['return ', '(', 'case ', '=~ ', '!'])('reads one after "%s"', (before) => {
    expect(gradleTokens(`${before}/'/`).at(-1)).toBe("/'/");
  });

  it.each([
    "i++ / 'b/c'",
    "i-- / 'b/c'",
    "count!! / 'b/c'",
    "`in` / 'b/c'",
    "a \\\n / 'b/c'",
    "a / 2 + 'b/c'",
    "f(1) / 'b/c'",
    "x[0] / 'b/c'",
    "'a' / 'b/c'",
    "returned / 'b/c'",
  ])('reads the slash of %s as a division', (text) => {
    expect(gradleTokens(text).filter((token) => token.includes('/'))).toEqual(['/', "'b/c'"]);
  });

  it('reads a slash that its line does not close as a single character', () => {
    expect(gradleTokens("= /a\n'b/c'").at(-1)).toBe("'b/c'");
    expect(gradleTokens('= /a')).toEqual(['=', ' ', '/', 'a']);
  });

  it('reads a slash after a comment by the code before the comment', () => {
    expect(gradleTokens("a /* b */ / 'c/d'").at(-1)).toBe("'c/d'");
  });

  it('reads a pattern with many unclosed expressions without backtracking', () => {
    const text = `= /${`${DOLLAR}{a}`.repeat(5000)}`;

    expect(gradleTokens(text).join('')).toBe(text);
  });
});

describe('withoutGradleComments', () => {
  it.each([
    [
      String.raw`x = /https:\/\// + googleJavaFormat()`,
      String.raw`x = /https:\/\// + googleJavaFormat()`,
    ],
    ["a / 2 // half\nb = 'x // y' /* c */ + 1", "a / 2  \nb = 'x // y'   + 1"],
    ['a/* b */c', 'a c'],
    ["match /it's/ // note\nb", "match /it's/  \nb"],
    [
      `uri("${DOLLAR}{property("h")\n  .orElse('x').map { it }}//m2") // c`,
      `uri("${DOLLAR}{property("h")\n  .orElse('x').map { it }}//m2")  `,
    ],
    [`a = "${DOLLAR}b ${DOLLAR}{c" // d`, `a = "${DOLLAR}b ${DOLLAR}{c"  `],
  ])('reads %j', (script, code) => {
    expect(withoutGradleComments(script)).toBe(code);
  });
});
