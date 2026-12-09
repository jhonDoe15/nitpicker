import { describe, expect, it } from 'vitest';
import { isPythonTouchedRule } from '../../../../languages/python/catalog/rules/touched-rules.mts';
import { fieldAt } from '../../../../scripts/json/fields.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { parseChangedLines } from '../../git/test-support/projects/changed-lines-views.mts';
import { type ComparedFinding, compareFindings } from '../test-support/typed-compare.mts';
import { EDITED_LINE_SENTENCE } from './touched-lines.mts';

const ROUTE =
  'If this is intended, add {"rule":"T201"} to "python.exceptions" in nitpicker.config.json.';

type Shape = readonly [string, string, string, string];
type Sources = { readonly base: string; readonly head: string };

function ruff(rule: string, subject: string, lines: readonly number[]) {
  return lines.map((line, index) => ({
    tool: 'ruff',
    rule,
    path: 'src/mod.py',
    identity: `fp:nitpicker/subject=${subject}${index === 0 ? '' : `#${String(index + 1)}`}`,
    message: `${subject}. ${ROUTE}`,
    classification: 'enforceable',
    location: { line },
  }));
}

function touched(hunks: readonly (readonly string[])[], sources?: Sources, file = 'src/mod.py') {
  const diff = [`diff --git a/${file} b/${file}`, `--- a/${file}`, `+++ b/${file}`];
  return {
    changedLines: parseChangedLines([...diff, ...hunks.flat()].join('\n'), '.', () =>
      sources === undefined ? new Map<string, Sources>() : new Map([[file, sources]]),
    ),
    isStrictRule: isPythonTouchedRule,
  };
}

const lineOf = (findings: readonly ComparedFinding[]): number[] =>
  findings.map((finding) => Number(fieldAt(finding, 'location', 'line')));

describe('findings that share a message in one file', () => {
  it('reports the magic number of an added function, not a legacy one further down', () => {
    const result = compareFindings({
      baseFindings: ruff('PLR2004', 'Magic value 3', [2, 6]),
      headFindings: ruff('PLR2004', 'Magic value 3', [2, 6, 12]),
      touchedCode: touched([
        ['@@ -4,0 +5,6 @@', '+def check(x):', '+    if x == 3:', '+        raise Error("three")'],
        ['+    return x', '+', '+'],
      ]),
    });

    expect(lineOf(result.newFindings)).toEqual([6]);
    expect(lineOf(result.unchangedFindings)).toEqual([2, 12]);
    expect(result.resolvedFindings).toEqual([]);
  });

  it('reports one new print when a second one is added above a legacy print', () => {
    const result = compareFindings({
      baseFindings: ruff('T201', '`print` found', [2, 7]),
      headFindings: ruff('T201', '`print` found', [2, 3, 8]),
      touchedCode: touched([['@@ -1,0 +2 @@', '+    print("new")']]),
    });

    expect(lineOf(result.newFindings)).toEqual([2]);
    expect(fieldAt(result.newFindings, 0, 'message')).toBe(`\`print\` found. ${ROUTE}`);
    expect(lineOf(result.unchangedFindings)).toEqual([3, 8]);
  });

  it('pairs the remaining occurrences by nearest line when their lines changed', () => {
    const result = compareFindings({
      baseFindings: ruff('B006', 'Mutable default', [3, 30]),
      headFindings: ruff('B006', 'Mutable default', [3, 20, 31]),
      touchedCode: touched([
        ['@@ -19,0 +20 @@', '+def g(c=[]):'],
        ['@@ -30 +31 @@', '-def f(a=[]):', '+def f(b=[]):'],
      ]),
    });

    expect(lineOf(result.newFindings)).toEqual([20]);
    expect(lineOf(result.unchangedFindings)).toEqual([3, 31]);
  });

  it('pairs findings numbered across functions when a function with the same line goes in between', () => {
    const inFunctions = (lines: readonly number[], symbols: readonly string[]) =>
      ruff('BLE001', 'Blind except', lines).map((finding, index) => ({
        ...finding,
        symbol: symbols[index],
      }));
    const result = compareFindings({
      baseFindings: inFunctions([3, 10], ['first', 'second']),
      headFindings: inFunctions([3, 10, 17], ['first', 'middle', 'second']),
      touchedCode: touched([['@@ -7,0 +8,7 @@', '+def middle():', '+    try:']]),
    });

    expect(result.newFindings.map((finding) => fieldOf(finding, 'symbol'))).toEqual(['middle']);
  });

  it('pairs by position without touched-code information', () => {
    const result = compareFindings({
      baseFindings: ruff('T201', '`print` found', [5, 9]),
      headFindings: ruff('T201', '`print` found', [1, 5, 9]),
    });

    expect(lineOf(result.newFindings)).toEqual([1]);
  });
});

describe('a legacy finding on a line the change edits', () => {
  it('says it is new because the line was edited, before the exception route', () => {
    const result = compareFindings({
      baseFindings: ruff('T201', '`print` found', [2]),
      headFindings: ruff('T201', '`print` found', [2]),
      touchedCode: touched([['@@ -2 +2 @@', '-    print("start")', '+    print("start", items)']]),
    });

    expect(result.newFindings.map((finding) => fieldOf(finding, 'message'))).toEqual([
      `\`print\` found. ${EDITED_LINE_SENTENCE} ${ROUTE}`,
    ]);
  });

  it('stays unchanged when the change only reformats the line', () => {
    const result = compareFindings({
      baseFindings: ruff('T201', '`print` found', [2]),
      headFindings: ruff('T201', '`print` found', [2]),
      touchedCode: touched([['@@ -2 +2 @@', "-    print( 'start' )", '+    print("start")']], {
        base: "def run():\n    print( 'start' )\n",
        head: 'def run():\n    print("start")\n',
      }),
    });

    expect(result.newFindings).toEqual([]);
  });
});

describe('findings that share a message on deleted, moved and added lines', () => {
  it('reports a print in new code as new when an identical legacy print was deleted elsewhere', () => {
    const result = compareFindings({
      baseFindings: ruff('T201', '`print` found', [2]),
      headFindings: ruff('T201', '`print` found', [6]),
      touchedCode: touched(
        [
          ['@@ -1,4 +0,0 @@', '-def old(items):', '-    print("debug", items)', '-', '-'],
          ['@@ -6,0 +3,4 @@', '+', '+', '+def brand_new(items):', '+    print("debug", items)'],
        ],
        {
          base: 'def old(items):\n    print("debug", items)\n\n\ndef keep():\n    return 1\n',
          head: 'def keep():\n    return 1\n\n\ndef brand_new(items):\n    print("debug", items)\n',
        },
      ),
    });

    expect(lineOf(result.newFindings)).toEqual([6]);
  });

  it('does not say an added line was edited', () => {
    const result = compareFindings({
      baseFindings: ruff('T201', '`print` found', [2]),
      headFindings: ruff('T201', '`print` found', [2]),
      touchedCode: touched(
        [['@@ -2 +2 @@', '-    print("a", first, second)', '+    print(other)']],
        {
          base: 'def run():\n    print("a", first, second)\n',
          head: 'def run():\n    print(other)\n',
        },
      ),
    });

    expect(result.newFindings.map((finding) => fieldOf(finding, 'message'))).toEqual([
      `\`print\` found. ${ROUTE}`,
    ]);
  });

  it('pairs very many findings in line order, whatever order the analyzer listed them in', () => {
    const lines = (count: number) => Array.from({ length: count }, (_, index) => index + 1);
    const pair = (heads: readonly unknown[]) =>
      compareFindings({
        baseFindings: ruff('T201', '`print` found', lines(500)),
        headFindings: heads,
      });
    const heads = ruff('T201', '`print` found', lines(600));

    expect(lineOf(pair(heads).newFindings)).toEqual(lines(600).slice(500));
    expect(lineOf(pair(heads.toReversed()).newFindings).toSorted((a, b) => a - b)).toEqual(
      lines(600).slice(500),
    );
  });
});

const BRANCH = 'Branch coverage is 50.00%; minimum is 95%.';
const PYTHON: Shape = ['Python branch coverage', 'coverage.py', 'src/mod.py', '    if x:'];
const REPEATED: readonly Shape[] = [
  PYTHON,
  ['Java branch coverage', 'jacoco', 'src/main/java/demo/Mod.java', '        if (x) {'],
  ['Kotlin branch coverage', 'jacoco', 'src/main/kotlin/demo/Mod.kt', '        if (x) {'],
  ['an ESLint finding', 'eslint', 'src/mod.ts', '  if (x) {'],
  ['Go branch coverage', 'coverage', 'shop/mod.go', '\tif x {'],
];

function repeated(
  [, tool, file, condition]: Shape,
  lines: readonly number[],
  rule = 'changed-branch-coverage',
) {
  return lines.map((line, index) => ({
    tool,
    rule,
    path: file,
    identity: `${condition.trim()}${index === 0 ? '' : `#${String(index + 1)}`}`,
    message: BRANCH,
    classification: 'enforceable',
    location: { line },
  }));
}

function source(
  [, , , condition]: Shape,
  conditions: readonly number[],
  { result = 1, length = 22 }: { readonly result?: number; readonly length?: number } = {},
): string {
  return lines(length, (line) => {
    if (conditions.includes(line)) {
      return condition;
    }
    return line === 6
      ? `    return ${String(result)}`
      : `    value${String(line)} = ${String(line)}`;
  });
}

function lines(length: number, text: (line: number) => string): string {
  return `${Array.from({ length }, (_, index) => text(index + 1)).join('\n')}\n`;
}

function editLine6(shape: Shape, conditions: readonly number[], file = shape[2]) {
  return touched(
    [['@@ -6 +6 @@', '-    return 1', '+    return 2']],
    { base: source(shape, conditions), head: source(shape, conditions, { result: 2 }) },
    file,
  );
}

describe('a repeated finding that appears on a line the change leaves alone', () => {
  it.each(REPEATED)(
    'is new for %s, and the legacy one elsewhere is resolved',
    (...shape: Shape) => {
      const result = compareFindings({
        baseFindings: repeated(shape, [2]),
        headFindings: repeated(shape, [4]),
        touchedCode: editLine6(shape, [2, 4]),
      });

      expect(lineOf(result.newFindings)).toEqual([4]);
      expect(lineOf(result.resolvedFindings)).toEqual([2]);
      expect(result.unchangedFindings).toEqual([]);
    },
  );

  it.each(REPEATED)('is new for %s next to a legacy one that stays', (...shape: Shape) => {
    const result = compareFindings({
      baseFindings: repeated(shape, [2, 20]),
      headFindings: repeated(shape, [2, 4]),
      touchedCode: editLine6(shape, [2, 4, 20]),
    });

    expect(lineOf(result.newFindings)).toEqual([4]);
    expect(lineOf(result.unchangedFindings)).toEqual([2]);
    expect(lineOf(result.resolvedFindings)).toEqual([20]);
  });

  it('is new when its line differs from the legacy one only in spacing', () => {
    const spaced = (text: string) =>
      text.replace('    if x:\n    value3', '    if  x :\n    value3');
    const result = compareFindings({
      baseFindings: repeated(PYTHON, [2]),
      headFindings: repeated(PYTHON, [4]),
      touchedCode: touched([['@@ -6 +6 @@', '-    return 1', '+    return 2']], {
        base: spaced(source(PYTHON, [2, 4])),
        head: spaced(source(PYTHON, [2, 4], { result: 2 })),
      }),
    });

    expect(lineOf(result.newFindings)).toEqual([4]);
  });

  it('compares from the reported column when the findings carry one', () => {
    const shape: Shape = ['ESLint', 'eslint', 'src/mod.ts', '  const a = foo(1);'];
    const code = (result: number) =>
      source(shape, [2], { result })
        .replace('value4 = 4', 'return foo(1);')
        .replace('    r', '  r');
    const at = (line: number, column: number) => ({
      ...repeated(shape, [line])[0],
      location: { line, column },
    });
    const result = compareFindings({
      baseFindings: [at(2, 13)],
      headFindings: [at(4, 10)],
      touchedCode: touched(
        [['@@ -6 +6 @@', '-    return 1', '+    return 2']],
        {
          base: code(1),
          head: code(2),
        },
        shape[2],
      ),
    });

    expect(lineOf(result.newFindings)).toEqual([4]);
  });

  it('is new in a renamed file too', () => {
    const result = compareFindings({
      baseFindings: repeated(PYTHON, [2]).map((finding) => ({ ...finding, path: 'src/old.py' })),
      headFindings: repeated(PYTHON, [4]),
      baseToHeadRenames: new Map([['src/old.py', 'src/mod.py']]),
      touchedCode: editLine6(PYTHON, [2, 4]),
    });

    expect(lineOf(result.newFindings)).toEqual([4]);
    expect(lineOf(result.resolvedFindings)).toEqual([2]);
  });
});

describe('a repeated finding the analyzer reports on another line of unchanged code', () => {
  it('still pairs in a file the change does not touch', () => {
    const result = compareFindings({
      baseFindings: repeated(PYTHON, [10]),
      headFindings: repeated(PYTHON, [12]),
      touchedCode: editLine6(PYTHON, [10, 12], 'src/other.py'),
    });

    expect(lineOf(result.unchangedFindings)).toEqual([12]);
  });

  it('still pairs when the line it moved to holds other code', () => {
    const result = compareFindings({
      baseFindings: repeated(PYTHON, [2]),
      headFindings: repeated(PYTHON, [5]),
      touchedCode: editLine6(PYTHON, [2]),
    });

    expect(lineOf(result.unchangedFindings)).toEqual([5]);
    expect(result.newFindings).toEqual([]);
  });

  it('still pairs without the source text of the file', () => {
    const result = compareFindings({
      baseFindings: repeated(PYTHON, [2]),
      headFindings: repeated(PYTHON, [4]),
      touchedCode: touched([['@@ -6 +6 @@', '-    return 1', '+    return 2']]),
    });

    expect(lineOf(result.unchangedFindings)).toEqual([4]);
  });

  it('still pairs in a file whose language has no source tokens', () => {
    const shape: Shape = ['plain text', 'vale', 'docs/notes.txt', 'if x:'];
    const result = compareFindings({
      baseFindings: repeated(shape, [2]),
      headFindings: repeated(shape, [4]),
      touchedCode: editLine6(shape, [2, 4]),
    });

    expect(lineOf(result.unchangedFindings)).toEqual([4]);
  });

  it('still pairs when the base had another finding of the same tool on that line', () => {
    const result = compareFindings({
      baseFindings: [...repeated(PYTHON, [2]), ...repeated(PYTHON, [4], 'other-rule')],
      headFindings: repeated(PYTHON, [4]),
      touchedCode: editLine6(PYTHON, [2, 4]),
    });

    expect(lineOf(result.unchangedFindings)).toEqual([4]);
    expect(lineOf(result.resolvedFindings)).toEqual([4]);
  });

  it('still pairs when the change deletes the legacy twin it was reported on', () => {
    const base = source(PYTHON, [10, 20]).split('\n');
    const deleted = base.slice(8, 12);
    const result = compareFindings({
      baseFindings: repeated(PYTHON, [10]),
      headFindings: repeated(PYTHON, [16]),
      touchedCode: touched([['@@ -9,4 +8,0 @@', ...deleted.map((text) => `-${text}`)]], {
        base: base.join('\n'),
        head: base.toSpliced(8, 4).join('\n'),
      }),
    });

    expect(lineOf(result.unchangedFindings)).toEqual([16]);
    expect(result.newFindings).toEqual([]);
  });

  it('still pairs a finding on a line the change only reformats', () => {
    const result = compareFindings({
      baseFindings: repeated(PYTHON, [2]),
      headFindings: repeated(PYTHON, [4]),
      touchedCode: touched(
        [['@@ -4 +4 @@', "-    if x :  print( 'b' )", '+    if x: print("b")']],
        {
          base: "def f(x):\n    if x: print('a')\n    y = 1\n    if x :  print( 'b' )\n",
          head: 'def f(x):\n    if x: print(\'a\')\n    y = 1\n    if x: print("b")\n',
        },
      ),
    });

    expect(lineOf(result.unchangedFindings)).toEqual([4]);
    expect(result.newFindings).toEqual([]);
  });
});
