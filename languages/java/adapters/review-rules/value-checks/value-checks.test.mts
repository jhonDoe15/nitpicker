import { describe, expect, it } from 'vitest';
import { VALUE_CHECK_EXCEPTION_RULES } from '../../../catalog/rules/review-rule-names.mts';
import { VALUE_CHECKS } from './value-check-texts.mts';

describe('the value check rule names', () => {
  it('lists every value check among the exception rules of the catalog', () => {
    expect(VALUE_CHECKS.map(({ rule }) => `pmd/${rule}`)).toEqual(VALUE_CHECK_EXCEPTION_RULES);
  });
});
