import { describe, expect, it } from 'vitest';
import { parseOutcomes } from './cargo-mutants.mts';
import { mutationFindings } from './mutant-findings.mts';

const SOURCE = [
  'pub fn last(prices: &[u64]) -> Option<u64> {',
  '    if a && b {',
  '        None',
  '    }',
  '}',
];
const ROOTS = {
  projectRoot: '/work',
  workspaceRoot: '/work',
  lineOf: (_file: string, line: number) => SOURCE[line - 1] ?? '',
};

function mutant(summary: string, span: object, extra: object = {}) {
  return {
    scenario: {
      Mutant: {
        file: 'src/lookup.rs',
        function: { function_name: 'last' },
        span,
        replacement: 'Some(0)',
        genre: 'FnValue',
        ...extra,
      },
    },
    summary,
  };
}

const BODY = { start: { line: 2, column: 5 }, end: { line: 4, column: 6 } };
const OPERATOR = { start: { line: 2, column: 10 }, end: { line: 2, column: 12 } };

function outcomes(baseline: string, mutants: readonly object[]): string {
  return JSON.stringify({ outcomes: [{ scenario: 'Baseline', summary: baseline }, ...mutants] });
}

const SURVIVED_ADVICE = [
  ' fails no test. Add an assertion that would.',
  'If no input can tell the two apart, simplify the code so this mutant disappears.',
].join(' ');

describe('mutationFindings', () => {
  it('reports each mutant no test caught, and counts each outcome', () => {
    const run = parseOutcomes(
      outcomes('Success', [
        mutant('MissedMutant', BODY),
        mutant('MissedMutant', OPERATOR, { genre: 'BinaryOperator', replacement: '||' }),
        mutant('CaughtMutant', BODY, { replacement: 'None' }),
        mutant('Unviable', BODY, { replacement: 'Default::default()' }),
      ]),
    );

    const findings = mutationFindings(run, ROOTS);

    expect(
      findings.map(({ rule, path, location, classification }) => [
        rule,
        path,
        location?.line,
        classification,
      ]),
    ).toEqual([
      ['mutant-survived', 'src/lookup.rs', 2, 'enforceable'],
      ['mutant-survived', 'src/lookup.rs', 2, 'enforceable'],
      ['mutation-summary', '.', undefined, 'descriptive'],
      ['mutation-summary', '.', undefined, 'descriptive'],
    ]);
    expect(findings.slice(0, 2).map(({ message }) => message)).toEqual([
      `Survived body of last at column 5: replacing this code with \`Some(0)\`${SURVIVED_ADVICE}`,
      `Survived operator at column 10: replacing \`&&\` with \`||\`${SURVIVED_ADVICE}`,
    ]);
  });

  it('describes mutants without a function, of other genres, or on blank lines, and skips outside files', () => {
    const run = parseOutcomes(
      outcomes('Success', [
        mutant('MissedMutant', OPERATOR, { function: undefined }),
        mutant('Timeout', OPERATOR, { genre: 'Custom' }),
        mutant('MissedMutant', { start: { line: 9, column: 1 }, end: { line: 9, column: 2 } }),
        mutant('MissedMutant', OPERATOR, { file: '../outside.rs' }),
      ]),
    );

    const findings = mutationFindings(run, ROOTS);

    expect(
      findings
        .slice(0, 3)
        .map(({ rule, identity, message, symbol, anchor }) => [
          rule,
          identity,
          message,
          symbol,
          anchor !== undefined,
        ]),
    ).toEqual([
      [
        'mutant-survived',
        '|FnValue|&&→Some(0)#1',
        `Survived function body at column 10: replacing \`&&\` with \`Some(0)\`${SURVIVED_ADVICE}`,
        undefined,
        true,
      ],
      ['mutant-timeout', 'last|Custom|&&→Some(0)#1', 'Timeout Custom at column 10', 'last', true],
      [
        'mutant-survived',
        'last|FnValue|→Some(0)#1',
        `Survived body of last at column 1: replacing \`''\` (an empty string) with \`Some(0)\`${SURVIVED_ADVICE}`,
        'last',
        false,
      ],
    ]);
  });

  it('notes that mutation testing skipped every mutant when the tests fail without one', () => {
    const findings = mutationFindings(parseOutcomes(outcomes('Failure', [])), ROOTS);

    expect(findings.map(({ rule, classification }) => [rule, classification])).toEqual([
      ['mutation-skipped', 'descriptive'],
    ]);
  });

  it('reports nothing when the change has no mutant', () => {
    expect(mutationFindings(parseOutcomes(JSON.stringify({ outcomes: [] })), ROOTS)).toEqual([]);
  });

  it('leaves generated files out of mutant findings and summaries', () => {
    const run = parseOutcomes(
      outcomes('Success', [
        mutant('MissedMutant', BODY, { file: 'src/generated/pbjson.rs' }),
        mutant('CaughtMutant', BODY, { file: 'src/generated/pbjson.rs' }),
        mutant('MissedMutant', BODY, { file: 'src/lookup.rs' }),
      ]),
    );

    const findings = mutationFindings(run, {
      ...ROOTS,
      generated: new Set(['src/generated/pbjson.rs']),
    });

    expect(findings.map(({ rule, path }) => [rule, path])).toEqual([
      ['mutant-survived', 'src/lookup.rs'],
      ['mutation-summary', '.'],
    ]);
  });
});
