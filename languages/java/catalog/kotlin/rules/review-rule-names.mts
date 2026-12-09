import { UNUSED_API_RULE_IDS } from '../../../../../shared/unused-api/unused-api-policy.mts';
import { NETWORK_RULE } from '../../rules/review-rule-names.mts';

export const NEGATIVE_WAIT_RULE = 'NegativeWaitInTest';
export const DISABLED_RULE = 'DisabledTest';
export const FOCUSED_RULE = 'FocusedTest';
export const RETRY_RULE = 'RetryInTest';
export const PER_TEST_START_RULE = 'ServerOrContainerPerTest';
export const CONTROL_FLOW_RULE = 'AssertionInControlFlow';
export const ESCAPING_RULE = 'CoroutineEscapesTest';
export const FLOAT_EQUALITY_RULE = 'FloatEqualityInTest';
export const WEAK_RULE = 'WeakAssertionInTest';
export const DROPPED_RULE = 'DroppedCallbackInTest';
export const MESSAGE_RULE = 'MessageAfterAssertion';
export const GLOBAL_STATE_RULE = 'GlobalStateLeakInTest';
export const CLOCK_RULE = 'RealClockInTest';
export const RANDOM_RULE = 'RandomInTest';
export const SHARED_STATE_RULE = 'SharedTestState';
export const RELAXED_MOCK_RULE = 'RelaxedMockInTest';
export const SPRING_UNUSED_CONTEXT_RULE = 'SpringUnusedContext';
export const FORWARDING_RULE = 'StaticForwardingWrapper';
export const METHOD_ALIAS_RULE = 'ForwardingMethodAlias';
export const SINGULAR_PLURAL_RULE = 'SingularAndPluralMember';
export const TIMEOUT_RULE = 'timeout-abandons-operation';
export const SUSPENDED_UPDATE_RULE = 'NonAtomicUpdateAcrossSuspension';
export const SWALLOWED_INTERRUPT_RULE = 'SwallowedInterrupt';
export const SWALLOWED_CANCELLATION_RULE = 'SwallowedCancellation';
export const SERVICE_LOOKUP_RULE = 'ServiceLocatorLookup';
export const VALIDATION_TARGET_RULE = 'ValidationAnnotationTarget';
export const UNBOUNDED_POOL_RULE = 'UnboundedThreadPool';
export const RECURSIVE_MAP_UPDATE_RULE = 'RecursiveMapUpdate';
export const STREAMED_ROWS_RULE = 'StreamedRowsCollected';
export const JAVA_ONLY_SPRING_RULE = 'SpringQueryConcatenation';
export const BLOCKING_RULE = 'BlockingCallInCoroutine';
export const BLOCKING_TIMEOUT_RULE = 'TimeoutWithoutSuspension';
const ISOLATION_RULES = [CLOCK_RULE, RANDOM_RULE, NETWORK_RULE];
export const HONESTY_RULES = [
  DISABLED_RULE,
  FOCUSED_RULE,
  RETRY_RULE,
  PER_TEST_START_RULE,
  CONTROL_FLOW_RULE,
  ESCAPING_RULE,
  FLOAT_EQUALITY_RULE,
  WEAK_RULE,
  DROPPED_RULE,
  MESSAGE_RULE,
  GLOBAL_STATE_RULE,
  ...ISOLATION_RULES,
  SHARED_STATE_RULE,
];
export const BLOCKING_RULES = [BLOCKING_RULE, BLOCKING_TIMEOUT_RULE];
export const REVIEW_TOOL = 'pmd';
export const SOURCE_TOOL = 'kotlin-source';
export const UNUSED_OPTION_RULE = UNUSED_API_RULE_IDS.unusedOption;
