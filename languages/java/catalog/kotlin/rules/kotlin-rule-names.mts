import { CATCH_LOG_RULE } from '../../rules/review-rule-names.mts';

export const TEST_ASSERTION_RULE = 'test-without-assertion';
export const SOURCE_RULE_IDS = [CATCH_LOG_RULE, TEST_ASSERTION_RULE];
export const KOTLINC_RULES = [
  'kotlinc/deprecation',
  'kotlinc/unchecked',
  'kotlinc/cast',
  'kotlinc/lint-not-run',
];
export const KOTLIN_CLASS_LIMIT_RULES = [
  'class-methods-limit',
  'class-fields-limit',
  'inheritance-depth-limit',
];
