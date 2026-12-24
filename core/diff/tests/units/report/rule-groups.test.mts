import { describe, expect, it } from 'vitest';
import { exceptionSentence } from '../../../../../shared/messages/exception-sentence.mts';
import {
  ruleGroupLines,
  withoutRoute,
} from '../../../reporting/format/rule-groups/rule-groups.mts';
import { foldMutants } from '../../../reporting/format/mutants.mts';
import { RULE_IDS } from '../../../../../shared/policy.mts';

const sentence: (entry: string, key?: string) => string = exceptionSentence;
const label = (text: string) => text;

const finding = (path: string, message: string) => ({ tool: 't', rule: 'r', path, message });

const routed = (path: string, entry: Readonly<Record<string, unknown>>) =>
  finding(path, `Fix it. ${sentence(JSON.stringify({ rule: 't/r', ...entry }))}`);

describe('findings grouped by rule', () => {
  it('counts repeated findings without a location', () => {
    const findings = [finding('a.ts', 'Fix it.'), finding('a.ts', 'Fix it.')];

    expect(ruleGroupLines(findings, label)).toStrictEqual(['  t/r: Fix it.', '    a.ts (2 times)']);
  });

  it('replaces the paths and packages that differ with placeholders', () => {
    const findings = [
      routed('a', { paths: ['a'], packages: ['x'], reason: '...' }),
      routed('b', { paths: ['b/sub'], packages: ['y'], reason: '...' }),
    ];
    const merged = { rule: 't/r', paths: ['<path>'], packages: ['<package>'], reason: '...' };

    expect(ruleGroupLines(findings, label).at(-1)).toBe(`    ${sentence(JSON.stringify(merged))}`);
  });

  it('keeps a shared path suffix in the placeholder', () => {
    const findings = [
      routed('a', { paths: ['a/**'], reason: '...' }),
      routed('b', { paths: ['b/**'], reason: '...' }),
    ];
    const merged = { rule: 't/r', paths: ['<path>/**'], reason: '...' };

    expect(ruleGroupLines(findings, label).at(-1)).toBe(`    ${sentence(JSON.stringify(merged))}`);
  });

  it.each([
    ['a sentence whose entry is not JSON', '{oops}'],
    ['a sentence whose entry is a list', '[1]'],
  ])('keeps %s in the message', (_name, entry) => {
    const message = `Fix it. ${sentence(entry)}`;

    expect(withoutRoute(finding('a', message))['message']).toBe(message);
  });
});

describe('folded mutant findings', () => {
  const mutant = (rule: string, line?: number) => ({
    tool: 'stryker',
    rule,
    path: 'a.ts',
    message: 'm',
    ...(line === undefined ? {} : { location: { line } }),
  });

  it('folds uncovered mutants without lines into one message without a span', () => {
    const [folded] = foldMutants([
      mutant(RULE_IDS.mutantNoCoverage),
      mutant(RULE_IDS.mutantNoCoverage),
    ]);

    expect(folded).toStrictEqual({
      tool: 'stryker',
      rule: RULE_IDS.mutantNoCoverage,
      path: 'a.ts',
      folded: true,
      message: 'top-level code: 2 mutants that no test runs. Add a test that reaches this code.',
    });
  });

  it('names no start line for hidden survivors that have none', () => {
    const survivors = Array.from({ length: 4 }, () => mutant(RULE_IDS.mutantSurvived));

    expect(foldMutants(survivors).at(-1)?.['message']).toBe(
      'and 1 more surviving mutant in top-level code (listed in the diagnostics file)',
    );
  });
});
