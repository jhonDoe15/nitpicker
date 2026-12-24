import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { compareFindings as compareFindingsUntyped } from '../../../../../core/diff/comparison/compare.mts';
import { fieldOf, fieldsOf, textOf } from '../../../../../shared/values/readers.mts';
import { callUntyped, findingsOf, type JavaFinding as Finding } from '../../typed/java-values.mts';
import {
  kotlinFindings as untypedKotlinFindings,
  projectWithKotlinReports,
  removeTemporaryProjects,
  rootReports,
} from '../../reporting/__tests__/kotlin-report-project.mts';
import { isJavaTouchedRule } from '../../../catalog/touched-rules.mts';
import { withDetektCountRatchets } from './detekt-counts.mts';

type DetektInput = {
  results: readonly unknown[];
  detektCounts?: readonly unknown[];
  functions?: readonly unknown[];
  source?: string;
};
type Touched = { changedLines: Map<string, unknown>; isStrictRule: (rule: string) => boolean };
type Comparison = {
  newFindings: Finding[];
  unchangedFindings: Finding[];
  resolvedFindings: Finding[];
};

const kotlinFindings: (root: string, tool: string) => Finding[] = untypedKotlinFindings;
function compareWith(input: {
  baseFindings: Finding[];
  headFindings: Finding[];
  touchedCode: Touched;
  unknownOnBase: undefined;
}): Record<string, unknown> {
  return fieldsOf(callUntyped(compareFindingsUntyped, input));
}

function compareFindings(input: {
  baseFindings: Finding[];
  headFindings: Finding[];
  touchedCode: Touched;
}): Comparison {
  const compared = compareWith({ ...input, unknownOnBase: undefined });
  return {
    newFindings: findingsOf(compared['newFindings']),
    unchangedFindings: findingsOf(compared['unchangedFindings']),
    resolvedFindings: findingsOf(compared['resolvedFindings']),
  };
}

function countOf(finding: Finding | undefined): unknown {
  return fieldOf(fieldOf(finding, 'ratchet'), 'value');
}

function firstOf(findings: Finding[]): Finding | undefined {
  return findings[0];
}

afterEach(removeTemporaryProjects);

const FILE = 'src/main/kotlin/demo/Bad.kt';

function result(rule: string, text: string, line: number, column = 9) {
  return {
    ruleId: `detekt.${rule}`,
    level: 'warning',
    message: { text },
    locations: [
      {
        physicalLocation: {
          artifactLocation: { uri: FILE },
          region: { startLine: line, startColumn: column },
        },
      },
    ],
  };
}

function detektOf({ results, detektCounts = [], functions = [], source }: DetektInput) {
  const root = projectWithKotlinReports();
  if (source !== undefined) {
    writeFileSync(path.join(root, FILE), source);
  }
  writeFileSync(
    path.join(rootReports(root), 'detekt.sarif'),
    JSON.stringify({ runs: [{ tool: { driver: { name: 'detekt' } }, results }] }),
  );
  writeFileSync(
    path.join(rootReports(root), 'kotlin-metrics.json'),
    JSON.stringify({ functions, files: [], types: [], detektCounts }),
  );
  return kotlinFindings(root, 'detekt');
}

const untouched = {
  changedLines: new Map([[FILE, { added: false, ranges: [[20, 21]], inserted: [[20, 21]] }]]),
  isStrictRule: () => true,
};

function compare(base: DetektInput, head: DetektInput) {
  return compareFindings({
    baseFindings: detektOf(base),
    headFindings: detektOf(head),
    touchedCode: untouched,
  });
}

const returns = (count: number): DetektInput => ({
  results: [
    result(
      'style.ReturnCount',
      `Function pick has ${String(count)} return statements which exceeds the limit of 2.`,
      6,
    ),
  ],
});

const THROWS_TEXT =
  'Too many throw statements in the function pick. The maximum number of allowed throw statements is 2.';
const throwsAt = (count: number, line = 6, column = 9): DetektInput => ({
  results: [result('style.ThrowsCount', THROWS_TEXT, line, column)],
  detektCounts: [{ file: FILE, rule: 'ThrowsCount', line, column, value: count }],
});

describe('detekt count findings on a legacy function', () => {
  it('fails a function whose return count grew and says from what', () => {
    const head = firstOf(detektOf(returns(4)));
    const grew = firstOf(compare(returns(3), returns(4)).newFindings);

    expect(grew?.message).toBe(
      `Return statements grew from 3 to 4. Put the new code in a new function. ${String(head?.message)}`,
    );
  });

  it('holds a function whose return count fell but is still over the limit', () => {
    const { newFindings, unchangedFindings } = compare(returns(4), returns(3));

    expect(newFindings).toEqual([]);
    expect(unchangedFindings.map(({ heldAtBase }) => heldAtBase)).toEqual([4]);
  });

  it('fails a throw count that grew although detekt leaves the count out of its message', () => {
    const { newFindings } = compare(throwsAt(3), throwsAt(4));

    expect(newFindings.map(({ message }) => textOf(message).split('. ')[0])).toEqual([
      'Throw statements grew from 3 to 4',
    ]);
  });

  it('keeps a throw count that did not change', () => {
    const { newFindings, unchangedFindings } = compare(throwsAt(3), throwsAt(3));

    expect(newFindings).toEqual([]);
    expect(unchangedFindings).toHaveLength(1);
  });

  it('finds the measured count on the reported line when the column differs', () => {
    const finding = firstOf(
      detektOf({
        results: [result('style.ThrowsCount', THROWS_TEXT, 6, 5)],
        detektCounts: [{ file: FILE, rule: 'ThrowsCount', line: 6, column: 9, value: 3 }],
      }),
    );

    expect(countOf(finding)).toBe(3);
  });

  it('leaves the finding without a ratchet when no measured count matches it', () => {
    const finding = firstOf(
      detektOf({
        results: [result('style.ThrowsCount', THROWS_TEXT, 6)],
        detektCounts: [{ file: FILE, rule: 'ThrowsCount', line: 7, column: 9, value: 3 }],
      }),
    );

    expect(finding?.['ratchet']).toBeUndefined();
  });

  it('holds a parameter list whose parameter was renamed and fails one that grew', () => {
    const parameters = (print: string, count: number): DetektInput => ({
      results: [
        result(
          'complexity.LongParameterList',
          `The function pick(${print}) has too many parameters. The current threshold is set to 6.`,
          6,
          13,
        ),
      ],
      detektCounts: [{ file: FILE, rule: 'LongParameterList', line: 6, column: 13, value: count }],
    });
    const seven = 'a: Int, b: Int, c: Int, d: Int, e: Int, f: Int, g: Int';

    expect(
      compare(parameters(seven, 7), parameters(seven.replace('a:', 'first:'), 7)).newFindings,
    ).toEqual([]);
    expect(
      compare(parameters(seven, 7), parameters(`${seven}, h: Int`, 8)).newFindings.map(
        ({ message }) => textOf(message).split('. ')[0],
      ),
    ).toEqual(['Parameters grew from 7 to 8']);
  });

  it('keeps an untouched loop when a loop before it in the function loses its extra jumps', () => {
    const LOOP =
      'The loop contains more than one break or continue statement. The code should be refactored to avoid multiple exit points.';
    const loops = (counts: number[][]): DetektInput => ({
      results: counts.map(([line = 0]) =>
        result('style.LoopWithTooManyJumpStatements', LOOP, line),
      ),
      detektCounts: counts.map(([line = 0, value = 0]) => ({
        file: FILE,
        rule: 'LoopWithTooManyJumpStatements',
        line,
        column: 9,
        value,
      })),
    });

    const { newFindings, unchangedFindings } = compare(
      loops([
        [7, 2],
        [12, 5],
      ]),
      loops([[12, 5]]),
    );

    expect(newFindings).toEqual([]);
    expect(unchangedFindings.map(({ heldAtBase }) => heldAtBase)).toEqual([5]);
  });

  it('holds a file with too many functions although detekt prints its absolute path', () => {
    const functions = (root: string, count: number): DetektInput => ({
      results: [
        result(
          'complexity.TooManyFunctions',
          `File '${root}/src/main/kotlin/demo/Bad.kt' with '${String(count)}' functions detected. Defined threshold inside files is set to '11'`,
          1,
          1,
        ),
      ],
    });

    const { newFindings, resolvedFindings } = compare(
      functions('/tmp/base', 14),
      functions('/tmp/head', 13),
    );

    expect(newFindings).toEqual([]);
    expect(resolvedFindings).toEqual([]);
  });

  it.each([
    ['complexity.LongMethod', 'The function pick is too long (61). The maximum length is 60.', 61],
    [
      'complexity.CyclomaticComplexMethod',
      "The function pick appears to be too complex based on Cyclomatic Complexity (complexity: 16). Defined complexity threshold for methods is set to '15'",
      16,
    ],
    [
      'complexity.CognitiveComplexMethod',
      "The function pick appears to be too complex based on Cognitive Complexity (complexity: 17). Defined complexity threshold for methods is set to '15'",
      17,
    ],
    [
      'complexity.ComplexCondition',
      "This condition is too complex (5). Defined complexity threshold for conditions is set to '4'",
      5,
    ],
    [
      'complexity.TooManyFunctions',
      "File '/work/src/main/kotlin/demo/Bad.kt' with '12' functions detected. Defined threshold inside files is set to '11'",
      12,
    ],
    [
      'complexity.NestedScopeFunctions',
      "The scope function 'let' is nested too deeply ('2'). Complexity threshold is set to '1'.",
      2,
    ],
    ['complexity.MethodOverloading', "The method 'pick' is overloaded 7 times.", 7],
    [
      'style.DestructuringDeclarationWithTooManyEntries',
      'The destructuring declaration contains 4 but only 3 are allowed.',
      4,
    ],
  ])('reads the count of %s from its message', (rule, text, value) => {
    const finding = firstOf(detektOf({ results: [result(rule, text, 6)] }));

    expect(countOf(finding)).toBe(value);
    expect(textOf(finding?.identity).endsWith(`|value:${String(value)}`)).toBe(true);
  });

  it.each([
    ['complexity.NestedBlockDepth', 'Function pick is nested too deeply.', 'NestedBlockDepth'],
    [
      'complexity.LargeClass',
      'Class Bad is too large. Consider splitting it into smaller pieces.',
      'LargeClass',
    ],
    [
      'style.LoopWithTooManyJumpStatements',
      'The loop contains more than one break or continue statement. The code should be refactored to avoid multiple exit points.',
      'LoopWithTooManyJumpStatements',
    ],
  ])('takes the count of %s from the Kotlin parser step', (rule, text, name) => {
    const finding = firstOf(
      detektOf({
        results: [result(rule, text, 6)],
        detektCounts: [{ file: FILE, rule: name, line: 6, column: 9, value: 5 }],
      }),
    );

    expect(countOf(finding)).toBe(5);
  });
});

describe('detekt findings that carry no line or no message', () => {
  const found = (rule: string, extra: Record<string, unknown>) => ({
    tool: 'detekt',
    rule: `detekt.${rule}`,
    path: FILE,
    identity: rule,
    classification: 'enforceable',
    ...extra,
  });
  const measured = [{ file: FILE, rule: 'ThrowsCount', value: 3 }];
  const ratchetsOf = (findings: Finding[]) =>
    withDetektCountRatchets(findings, measured).map((finding) => countOf(finding));

  it('takes no count for a finding without a location or a message to read it from', () => {
    expect(
      ratchetsOf([
        found('style.ThrowsCount', { location: { line: 6 } }),
        found('style.ReturnCount', {}),
        found('style.ReturnCount', { message: 'Function pick returns too often.' }),
      ]),
    ).toEqual([undefined, undefined, undefined]);
  });

  it('counts a measured finding that has no location and no message', () => {
    expect(ratchetsOf([found('style.ThrowsCount', {})])).toEqual([3]);
  });
});

describe('detekt count findings on a renamed legacy function', () => {
  const RETURNS = ['        if (flag) return 1', '        if (!flag) return 2', '        return 3'];

  function pick(name: string, returns: string[] = RETURNS): DetektInput {
    const source = ['package demo', '', 'class Bad {', `    fun ${name}(flag: Boolean): Int {`];
    return {
      source: `${[...source, ...returns, '    }', '}'].join('\n')}\n`,
      functions: [
        {
          file: FILE,
          name: `Bad.${name}`,
          start: 4,
          end: 5 + returns.length,
          lines: 2 + returns.length,
          statements: returns.length,
          maxControlNesting: 1,
          parameters: 1,
          complexity: 3,
        },
      ],
      results: [
        result(
          'style.ReturnCount',
          `Function ${name} has ${String(returns.length)} return statements which exceeds the limit of 2.`,
          4,
        ),
      ],
    };
  }

  function compareRenamed(base: DetektInput, head: DetektInput, inserted: number[][] = []) {
    return compareFindings({
      baseFindings: detektOf(base),
      headFindings: detektOf(head),
      touchedCode: {
        changedLines: new Map([[FILE, { added: false, ranges: [[4, 4], ...inserted], inserted }]]),
        isStrictRule: isJavaTouchedRule,
      },
    });
  }

  it('keeps the count of a function renamed without other edits', () => {
    const { newFindings, resolvedFindings, unchangedFindings } = compareRenamed(
      pick('pick'),
      pick('choose'),
    );

    expect(newFindings).toEqual([]);
    expect(resolvedFindings).toEqual([]);
    expect(unchangedFindings.map(({ message }) => textOf(message).split(' which')[0])).toEqual([
      'Function choose has 3 return statements',
    ]);
  });

  it('fails a renamed function whose count grew', () => {
    const grown = ['        if (flag) return 0', ...RETURNS];
    const { newFindings, resolvedFindings } = compareRenamed(pick('pick'), pick('choose', grown), [
      [5, 5],
    ]);

    expect(newFindings.map(({ message }) => textOf(message).split(' which')[0])).toEqual([
      'Function choose has 4 return statements',
    ]);
    expect(resolvedFindings.map(({ message }) => textOf(message).split(' which')[0])).toEqual([
      'Function pick has 3 return statements',
    ]);
  });
});
