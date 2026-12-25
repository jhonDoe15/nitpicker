import { describe, expect, it } from 'vitest';
import { type Broken, compareForms } from '../../test-support/equal-forms/run-forms.mts';
import {
  brokenCasesOf,
  type FormCase,
  readFormCases,
} from '../../test-support/equal-forms/table.mts';

const INPUTS = 4000;
const NOT_ABOUT_THE_ANSWER = new Set([
  'not-short',
  'reads-once',
  'no-narrowing',
  'can-be-long',
  'line-break',
]);
const cases = readFormCases();
const seeds = Array.from({ length: INPUTS }, (_, seed) => seed);

function firstDifference(formCase: FormCase, broken?: Broken): number | undefined {
  return seeds.find((seed) => !compareForms(formCase, seed, broken).same);
}

describe('the table of equal forms on generated inputs', () => {
  it.each(cases)('gives the same answer for $form.slow', (formCase) => {
    expect(firstDifference(formCase)).toBeUndefined();
  });

  it.each(cases)('runs no callback more often than $form.slow', (formCase) => {
    expect(seeds.find((seed) => compareForms(formCase, seed).extraCalls)).toBeUndefined();
  });

  it.each(
    cases.flatMap(brokenCasesOf).filter(({ condition }) => !NOT_ABOUT_THE_ANSWER.has(condition)),
  )('needs $condition on $hole of $form.slow', ({ pair, form, hole, condition }) => {
    expect(firstDifference({ pair, form }, { hole, condition })).toBeGreaterThanOrEqual(0);
  });
});
