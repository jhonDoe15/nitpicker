export const ROUND_TRIP_RULE = 'UntestedRoundTrip';
export const ROUND_TRIP_EXCEPTION_RULE = `pmd/${ROUND_TRIP_RULE}`;
export const SPRING_CONTEXT_RULE = 'SpringContextPerMockSet';
export const SPRING_CONTEXT_EXCEPTION_RULE = `pmd/${SPRING_CONTEXT_RULE}`;
export const COPIED_CONSTANT_RULE = 'CopiedConstantInTest';
export const COPIED_CONSTANT_EXCEPTION_RULE = `pmd/${COPIED_CONSTANT_RULE}`;
export const COPY_PASTED_TEST_RULE = 'CopyPastedTest';
export const COPY_PASTED_TEST_EXCEPTION_RULE = `pmd/${COPY_PASTED_TEST_RULE}`;
export const MAX_VALUE_RULE = 'MaxValueOverflow';
export const MAX_VALUE_EXCEPTION_RULE = `pmd/${MAX_VALUE_RULE}`;
export const FIXED_DELAY_RULE = 'UninjectableDelay';
export const FIXED_DELAY_EXCEPTION_RULE = `pmd/${FIXED_DELAY_RULE}`;
export const MUTATING_METHOD_RULE = 'MutatingMethodInDomain';
export const MUTATING_METHOD_EXCEPTION_RULE = `pmd/${MUTATING_METHOD_RULE}`;
export const DELEGATE_SKIPS_DEFAULT_RULE = 'DelegateSkipsDefaultMethod';
export const DELEGATE_SKIPS_DEFAULT_EXCEPTION_RULE = `pmd/${DELEGATE_SKIPS_DEFAULT_RULE}`;
export const HIDDEN_INHERITED_FIELD_RULE = 'HiddenInheritedField';
export const HIDDEN_INHERITED_FIELD_EXCEPTION_RULE = `pmd/${HIDDEN_INHERITED_FIELD_RULE}`;
export const NULL_FALL_THROUGH_RULE = 'NullBranchFallThrough';
export const NULL_FALL_THROUGH_EXCEPTION_RULE = `pmd/${NULL_FALL_THROUGH_RULE}`;
export const NULLABLE_RETURN_RULE = 'NullableReturnUse';
export const NULLABLE_RETURN_EXCEPTION_RULE = `pmd/${NULLABLE_RETURN_RULE}`;
export const SELF_RECURSION_RULE = 'SelfRecursion';
export const SELF_RECURSION_EXCEPTION_RULE = `pmd/${SELF_RECURSION_RULE}`;
export const TEST_ONLY_TOOL = 'coupling';
export const TEST_ONLY_RULE = 'test-only-export';
export const TEST_ONLY_EXCEPTION_RULE = `${TEST_ONLY_TOOL}/${TEST_ONLY_RULE}`;
export const NEEDLESS_PUBLIC_RULE = 'needless-public-type';
export const UNUSED_CLASS_RULE = 'unused-class';
export const UNUSED_METHOD_RULE = 'unused-method';
export const UNREAD_PARAMETER_RULE = 'unread-parameter';
export const DUPLICATE_CLASS_RULE = 'duplicate-class';
export const TEST_RUNTIME_TOOL = 'test-runtime';
export const CONSOLE_RULE = 'test-console-output';
export const CONSOLE_EXCEPTION_RULE = `${TEST_RUNTIME_TOOL}/${CONSOLE_RULE}`;
export const UNRUN_TEST_RULE = 'test-not-run';
export const UNRUN_TEST_EXCEPTION_RULE = `${TEST_RUNTIME_TOOL}/${UNRUN_TEST_RULE}`;
export const PATTERN_TRANSLATION_RULE = 'PatternTranslation';
export const EXPANDING_REPLACEMENT_RULE = 'ExpandingReplacement';
export const UNESCAPED_HTML_RULE = 'UnescapedHtmlValue';
const STRING_CALL_RULES = [
  PATTERN_TRANSLATION_RULE,
  EXPANDING_REPLACEMENT_RULE,
  UNESCAPED_HTML_RULE,
];
export const STRING_CALL_EXCEPTION_RULES = STRING_CALL_RULES.map((rule) => `pmd/${rule}`);
export const RESPONSE_BODY_RULE = 'UncheckedResponseBody';
export const NAN_GUARD_RULE = 'NanOnlyGuard';
export const NEGATIVE_COUNT_RULE = 'NegativeCountArgument';
export const INDEX_BOUND_RULE = 'IndexBoundOffByOne';
export const BACKOFF_RULE = 'BackoffShiftOverflow';
export const WALL_CLOCK_RULE = 'WallClockElapsed';
export const AFFIX_BOUNDARY_RULE = 'AffixWithoutBoundary';
export const AFFIX_REPLACE_RULE = 'AffixRemovedByReplace';
export const CASE_LOOKUP_RULE = 'CaseMismatchedLookup';
export const PRECONDITION_MESSAGE_RULE = 'PreconditionMessageNamesOtherValue';
export const QUERY_TEXT_RULE = 'MalformedQueryText';
export const OBJECT_LISTING_RULE = 'UnpagedListing';
export const VALUE_CHECK_EXCEPTION_RULES = [
  RESPONSE_BODY_RULE,
  NAN_GUARD_RULE,
  NEGATIVE_COUNT_RULE,
  INDEX_BOUND_RULE,
  BACKOFF_RULE,
  WALL_CLOCK_RULE,
].map((rule) => `pmd/${rule}`);
export const MINED_EXCEPTION_RULES = [
  AFFIX_BOUNDARY_RULE,
  AFFIX_REPLACE_RULE,
  CASE_LOOKUP_RULE,
  PRECONDITION_MESSAGE_RULE,
  QUERY_TEXT_RULE,
  OBJECT_LISTING_RULE,
].map((rule) => `pmd/${rule}`);
export const CATCH_LOG_RULE = 'catch-log-without-exception';
export const FIXED_SLEEP_RULE = 'FixedSleepInTest';
export const NETWORK_RULE = 'NetworkInTest';
export const MOCKED_SUBJECT_RULE = 'MockedSubjectInTest';
export const STATIC_MOCK_RULE = 'StaticMockOfProjectType';
export const ENUM_PREDICATE_RULE = 'ExhaustiveEnumPredicate';
export const LOCK_ORDER_RULE = 'LockOrderInversion';
export const FIELD_LOCKING_RULE = 'InconsistentFieldLocking';
export const LOAD_EFFECT_RULE = 'ClassLoadEffect';
export const REUSABLE_OBJECT_RULE = 'ReusableObjectPerCall';
export const MEMBER_CYCLE_RULE = 'GeneratedMemberCycle';
export const SKIPPED_SUPER_RULE = 'GeneratedEqualsSkipsSuperclass';
