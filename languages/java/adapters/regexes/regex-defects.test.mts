import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { javaStringLiteral, withRegexDefects } from './regex-defects.mts';
import { adviceProblems } from '../../../../shared/messages/advice/finding-advice.mts';
import { callUntyped } from '../typed/java-values.mts';
import { routeFields } from '../../../../shared/messages/exception-sentence.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-regex-'));
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function only<Item>(items: readonly Item[]): Item {
  const [first] = items;
  if (first === undefined) {
    throw new Error('Expected one item');
  }
  return first;
}

function candidates(code: string, { from = 0 }: { from?: number } = {}) {
  const file = 'Patterns.java';
  const text = `class Patterns {\n${code}\n}\n`;
  writeFileSync(path.join(root, file), text);
  const before = text.slice(0, text.indexOf('"', text.indexOf(code) + from)).split('\n');
  const findings = ['RegexPartDefect', 'BacktrackingRegex'].map((rule) => ({
    tool: 'pmd',
    rule,
    path: file,
    identity: `id-${rule}`,
    message: 'generic',
    location: { line: before.length, column: (before.at(-1) ?? '').length + 1 },
  }));
  return withRegexDefects(findings, root);
}

function reported(line: string) {
  return candidates(line).map(({ rule, message }) => [rule, message?.split('.')[0]]);
}

describe('Java regex pattern defects', () => {
  it.each([
    [
      'Pattern.compile',
      '  Pattern P = Pattern.compile("a|b|a");',
      'Unexpected duplicate alternative',
    ],
    [
      'String.matches',
      '  boolean m(String s) { return s.matches("[\\\\w_]+"); }',
      "'_' (U+005f) is already included in '\\w'",
    ],
    [
      'String.split',
      '  String[] s(String s) { return s.split("x{1}"); }',
      'Unexpected useless quantifier',
    ],
    ['flags 0', '  Pattern P = Pattern.compile("a|b|a", 0);', 'Unexpected duplicate alternative'],
    [
      'CASE_INSENSITIVE with UNICODE_CASE',
      '  Pattern P = Pattern.compile("[a-zA-Z]", Pattern.CASE_INSENSITIVE | Pattern.UNICODE_CASE);',
      'Unexpected duplicate',
    ],
    [
      'a CASE_INSENSITIVE flag',
      '  Pattern P = Pattern.compile("[a-zA-Z]", Pattern.CASE_INSENSITIVE);',
      'Unexpected duplicate',
    ],
  ])('reports %s', (_name, line, start) => {
    expect(reported(line)).toEqual([['RegexPartDefect', start]]);
  });

  it('keeps backtracking under its own rule and gives each defect its own identity', () => {
    const found = candidates('  Pattern P = Pattern.compile("(\\\\s*\\\\w+)*x|a|a");');

    expect(found.map(({ rule }) => rule).toSorted()).toEqual([
      'BacktrackingRegex',
      'RegexPartDefect',
    ]);
    expect(new Set(found.map(({ identity }) => identity)).size).toBe(found.length);
  });

  it('reports a pattern with several quantifier pairs once per call site', () => {
    const pattern = '"^[a-z]*[a-z0-9]*[0-9a-z]*$"';
    const call = (text: string) => `${text}.matches(${pattern})`;
    const line = `  boolean m(String s, String t) { return ${call('s')} || ${call('t')}; }`;
    writeFileSync(path.join(root, 'Doubled.java'), `class Doubled {\n${line}\n}\n`);
    const at = (from: number) => ({
      tool: 'pmd',
      rule: 'BacktrackingRegex',
      path: 'Doubled.java',
      identity: 'x',
      message: 'generic',
      location: { line: 2, column: line.indexOf('"', from) + 1 },
    });

    const found = withRegexDefects([at(0), at(line.indexOf('t.matches'))], root);

    expect(found.map(({ rule }) => rule)).toEqual(['BacktrackingRegex', 'BacktrackingRegex']);
    expect(new Set(found.map(({ identity }) => identity)).size).toBe(2);
  });

  it('reads the literal PMD points at, not an earlier string on the line', () => {
    const line = '  String[] s(String s) { return s.replace("a|a", "b").split("x{1}"); }';

    expect(
      candidates(line, { from: line.indexOf('split') }).map(
        ({ message }) => message?.split('.')[0],
      ),
    ).toEqual(['Unexpected useless quantifier']);
  });

  it('keys the identity on the pattern, so a site above does not change it', () => {
    const line = '  boolean m(String s) { return s.matches("a|b|a"); }';
    const alone = only(candidates(line));
    const code = `  Pattern Q = Pattern.compile("^[a-z]+$");\n${line}`;
    const below = only(candidates(code, { from: code.indexOf('matches') }));

    expect(below.identity).toBe(alone.identity);
  });

  it.each([
    ['a clean pattern', '  Pattern P = Pattern.compile("^[a-z]+-\\\\d+$");'],
    ['a possessive quantifier', '  Pattern P = Pattern.compile("a|b|a++");'],
    ['a POSIX class', '  Pattern P = Pattern.compile("\\\\p{Alpha}|\\\\p{Alpha}");'],
    ['a COMMENTS flag', '  Pattern P = Pattern.compile("a|a", Pattern.COMMENTS);'],
    ['a flags variable', '  Pattern p(int f) { return Pattern.compile("a|a", f); }'],
    ['a flags call', '  Pattern p() { return Pattern.compile("a|a", flags(1)); }'],
    ['a split limit', '  String[] s(String s) { return s.split("[ab]", 2); }'],
  ])('leaves %s alone', (_name, line) => {
    expect(candidates(line)).toEqual([]);
  });

  it('keeps the exception sentence and fields of a routed PMD finding', () => {
    writeFileSync(
      path.join(root, 'Charset.java'),
      'class Charset {\n  Pattern P = Pattern.compile("(?i)\\\\bcharset=\\\\s*(?:[\\"\'])?x");\n}\n',
    );
    const route =
      'If this is intended, add {"rule":"pmd/RegexPartDefect","paths":["Charset.java"],"reason":"..."} ' +
      'to "exceptions" in nitpicker.config.json.';
    const message = `PMD message. ${route}`;
    const finding = {
      tool: 'pmd',
      rule: 'RegexPartDefect',
      path: 'Charset.java',
      identity: 'x',
      message,
      location: { line: 2, column: 29 },
      ...routeFields(message),
    };

    const defect = only(withRegexDefects([finding], root));

    expect([defect.message, callUntyped(adviceProblems, defect)]).toEqual([
      'Unexpected unnecessary non-capturing group. This group can be removed without changing the behaviour ' +
        `of the regex. Write the simpler form: it matches the same text. ${route}`,
      [],
    ]);
    expect(routeFields(defect.message ?? '')).toEqual(routeFields(message));
  });

  it('keeps findings of other rules', () => {
    const other = {
      tool: 'pmd',
      rule: 'PlainTextRegex',
      path: 'X.java',
      identity: 'x',
      message: 'm',
    };

    expect(withRegexDefects([other], root)).toEqual([other]);
  });

  it.each([
    ['"a\\\\d"', 'a\\d'],
    ['"tab\\there"', 'tab\there'],
    ['"\\u0041\\101"', 'AA'],
    ['"q\\"x"', 'q"x'],
  ])('decodes the literal %s', (source, value) => {
    expect(javaStringLiteral(source, 0)?.value).toBe(value);
  });

  it('reads only the flagged line of a file with carriage-return line endings', () => {
    writeFileSync(
      path.join(root, 'Old.java'),
      'class Old {\r  int size;\r  Pattern P = Pattern.compile("a|b|a");\r}\r',
    );
    const finding = { tool: 'pmd', rule: 'RegexPartDefect', path: 'Old.java', message: 'generic' };

    expect([
      withRegexDefects([{ ...finding, location: { line: 2, column: 3 } }], root),
      withRegexDefects([{ ...finding, location: { line: 3, column: 3 } }], root).map(
        ({ message }) => message?.split('.')[0],
      ),
    ]).toEqual([[], ['Unexpected duplicate alternative']]);
  });

  it.each([
    ['an unknown escape', '"a\\qb"'],
    ['no literal at the offset', 'x = 1;'],
    ['a text block', '"""\n  a|a\n  """'],
  ])('reads nothing from %s', (_name, source) => {
    expect(javaStringLiteral(source, 0)).toBeUndefined();
  });

  it('drops a PMD regex finding whose pattern cannot be located, and reads a missing column as 1', () => {
    writeFileSync(
      path.join(root, 'Lost.java'),
      'Pattern.compile("a|b|a");\nint x;\ns.split("a\\q");\n',
    );
    const at = (file: string, location?: { line: number; column?: number }) => ({
      tool: 'pmd',
      rule: 'RegexPartDefect',
      path: file,
      message: 'generic',
      ...(location === undefined ? {} : { location }),
    });

    expect(
      [
        at('Lost.java'),
        at('../Outside.java', { line: 1 }),
        at('Gone.java', { line: 1 }),
        at('Lost.java', { line: 2 }),
        at('Lost.java', { line: 3 }),
        at('Lost.java', { line: 1 }),
      ].map((finding) => withRegexDefects([finding], root).length),
    ).toEqual([0, 0, 0, 0, 0, 1]);
  });

  it('reads a pattern that no call surrounds', () => {
    expect(reported('  String P = "a|b|a";')).toEqual([
      ['RegexPartDefect', 'Unexpected duplicate alternative'],
    ]);
  });
});
