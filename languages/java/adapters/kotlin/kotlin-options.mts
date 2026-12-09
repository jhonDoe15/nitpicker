import { JAVA_SIZE_RULES } from '../../../../shared/project-rules/size-rules.mts';
import { SHARED_EXCEPTION_RULES } from '../../../../shared/policy.mts';
import { SPRING_CONFIG_RULE_IDS } from '../spring/java-spring.mts';
import { KOTLIN_LISTED_RULES } from './rules/kotlin-messages.mts';
import { SOURCE_RULE_IDS } from './rules/kotlin-rules.mts';
import { TEST_ONLY_EXCEPTION_RULE } from '../review-rules/test-only/test-only-classes.mts';
import { CONSOLE_EXCEPTION_RULE } from '../test-times/console-findings.mts';
import { KOTLIN_REVIEW_EXCEPTION_RULES } from './review-rules/review-rules.mts';
import { UNRUN_TEST_EXCEPTION_RULE } from '../test-runs/unrun-tests.mts';
import { ROUND_TRIP_EXCEPTION_RULE } from '../review-rules/round-trips/round-trips.mts';
import { COPIED_CONSTANT_EXCEPTION_RULE } from '../review-rules/copied-constants/copied-constants.mts';
import { MAX_VALUE_EXCEPTION_RULE } from '../review-rules/max-value-sums/max-value-sums.mts';
import { FIXED_DELAY_EXCEPTION_RULE } from '../review-rules/fixed-delays/fixed-delays.mts';
import { MUTATING_METHOD_EXCEPTION_RULE } from '../review-rules/mutating-methods/mutating-methods.mts';
import { DELEGATE_SKIPS_DEFAULT_EXCEPTION_RULE } from '../review-rules/delegate-defaults/delegate-skips-default.mts';
import { HIDDEN_INHERITED_FIELD_EXCEPTION_RULE } from '../review-rules/hidden-fields/hidden-inherited-field.mts';
import { NULL_FALL_THROUGH_EXCEPTION_RULE } from '../review-rules/null-fall-through/null-fall-through.mts';
import { NULLABLE_RETURN_EXCEPTION_RULE } from '../review-rules/nullable-returns/nullable-returns.mts';
import { SELF_RECURSION_EXCEPTION_RULE } from '../review-rules/self-recursion/self-recursion.mts';
import { MINED_EXCEPTION_RULES } from '../review-rules/mined/mined-rules.mts';
import { STRING_CALL_EXCEPTION_RULES } from '../review-rules/string-calls/string-calls.mts';
import { VALUE_CHECK_EXCEPTION_RULES } from '../review-rules/value-checks/value-checks.mts';

export const KOTLIN_EXCEPTION_RULES: string[] = [
  ...new Set([
    ...SOURCE_RULE_IDS,
    ...SPRING_CONFIG_RULE_IDS,
    ...SHARED_EXCEPTION_RULES,
    ...JAVA_SIZE_RULES,
    'test-runtime/slow-test',
    CONSOLE_EXCEPTION_RULE,
    UNRUN_TEST_EXCEPTION_RULE,
    TEST_ONLY_EXCEPTION_RULE,
    ROUND_TRIP_EXCEPTION_RULE,
    COPIED_CONSTANT_EXCEPTION_RULE,
    MAX_VALUE_EXCEPTION_RULE,
    ...STRING_CALL_EXCEPTION_RULES,
    ...VALUE_CHECK_EXCEPTION_RULES,
    ...MINED_EXCEPTION_RULES,
    NULL_FALL_THROUGH_EXCEPTION_RULE,
    NULLABLE_RETURN_EXCEPTION_RULE,
    SELF_RECURSION_EXCEPTION_RULE,
    FIXED_DELAY_EXCEPTION_RULE,
    MUTATING_METHOD_EXCEPTION_RULE,
    DELEGATE_SKIPS_DEFAULT_EXCEPTION_RULE,
    HIDDEN_INHERITED_FIELD_EXCEPTION_RULE,
    ...KOTLIN_LISTED_RULES,
    ...KOTLIN_REVIEW_EXCEPTION_RULES,
  ]),
];
