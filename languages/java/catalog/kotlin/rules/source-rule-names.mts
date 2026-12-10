import { JVM_REGEX_RULES } from '../../../../../shared/rules/regex/jvm-patterns.mts';

export const CHILD_OUTLIVES_RESOURCE_RULE = 'ChildCoroutineOutlivesResource';
export const SUSPEND_CLEANUP_RULE = 'SuspendFunInFinallySection';
export const UNBOUNDED_FAN_OUT = 'UnboundedFanOut';
export const UNSAFE_CAST_OPERATOR = 'UnsafeCastOperator';
export const LIST_USED_AS_SET = 'ListUsedAsSet';
export const LINEAR_LOOKUP_IN_LOOP = 'LinearLookupInLoop';
export const REDUNDANT_STREAM_STEP = 'RedundantStreamStep';
export const SORT_FOR_EXTREME = 'SortForExtreme';
export const NULL_MAP_VALUE = 'NullMapValue';
export const FUTURE_WITHOUT_EXCEPTION = 'FutureWithoutException';
export const UNHANDLED_ROOT_COROUTINE = 'UnhandledRootCoroutine';
export const REACTOR_BLOCK_WITHOUT_TIMEOUT = 'ReactorBlockWithoutTimeout';
export const UNBOUNDED_WAIT = 'UnboundedWait';
export const HTTP_VALUE_CASE = 'HttpValueCase';
export const HAND_SPLIT_HTTP_HEADER = 'HandSplitHttpHeader';
export const CLEANUP_SKIPPED_ON_FAILURE = 'CleanupSkippedOnFailure';
export const UNBOUNDED_COLLECTION_PROPERTY = 'UnboundedCollectionProperty';
export const CACHED_DEFERRED_KEEPS_FAILURE = 'CachedDeferredKeepsFailure';
export const PENDING_FUTURES_NOT_FAILED_ON_CLOSE = 'PendingFuturesNotFailedOnClose';
export const TIMER_NOT_STOPPED_ON_CLOSE = 'TimerNotStoppedOnClose';
export const REPEATED_STRING_LITERAL = 'RepeatedStringLiteral';
export const LOG_FORMAT_ARGUMENTS = 'LogFormatArguments';
export const LOG_EXCEPTION_FIRST = 'LogExceptionFirst';
export const SIMPLER_BOOLEAN_LOGIC = 'SimplerBooleanLogic';
export const OPERAND_SLIP = 'OperandSlip';
export const PROCESS_WAIT_WITHOUT_TIMEOUT = 'ProcessWaitWithoutTimeout';
export const CONSTANT_LOOKUP_IN_LOOP = 'ConstantLookupInLoop';
export const REPEATED_CALL = 'RepeatedCall';
export const UNCLOSED_INLINE_RESOURCE = 'UnclosedInlineResource';
export const LOG_STRING_CONCATENATION = 'LogStringConcatenation';
export const SHELL_COMMAND = 'ShellCommand';
export const STANDARD_STREAM_OUTSIDE_ENTRY_POINT = 'StandardStreamOutsideEntryPoint';
export const CATCH_ONLY_LOGS_OR_RETURNS_DEFAULT = 'CatchOnlyLogsOrReturnsDefault';
export const LOG_AND_RETHROW = 'LogAndRethrow';
export const BOOLEAN_FLAG_PARAMETER = 'BooleanFlagParameter';
export const MUTABLE_MODULE_STATE = 'MutableModuleState';
export const GENERIC_TYPE_NAME = 'GenericTypeName';
export const GENERIC_FILE_NAME = 'GenericFileName';
export const GENERIC_PACKAGE_NAME = 'GenericPackageName';
export const GENERATED_ON_HAND_WRITTEN_CODE = 'GeneratedOnHandWrittenCode';
export const JVM_SYNTHETIC_ON_HAND_WRITTEN_CODE = 'JvmSyntheticOnHandWrittenCode';
export const MUTATION_IGNORE_MARKER = 'MutationIgnoreMarker';
export const COMMENTED_OUT_CODE = 'CommentedOutCode';
export const HARDCODED_SECRET = 'HardcodedSecret';
export const CREDENTIAL_LITERAL = 'CredentialLiteral';
export const SECRET_IN_LOG = 'SecretInLog';
export const TEST_CLASS_WITHOUT_TEST_CASES = 'TestClassWithoutTestCases';
export const DETACHED_TEST_CASE = 'DetachedTestCase';
export const TEST_HELPER_IN_SOURCE = 'TestHelperInSource';
export const HTTP_WITHOUT_TIMEOUT = 'HttpWithoutTimeout';
export const UNSAFE_DESERIALIZATION = 'UnsafeDeserialization';
export const WEAK_HASH = 'WeakHash';
export const TLS_VERIFICATION_OFF = 'TlsVerificationOff';
export const SQL_STRING_BUILDING = 'SqlStringBuilding';
export const COMPATIBILITY_SHIM = 'CompatibilityShim';
export const PARAMETER_MUTATION = 'ParameterMutation';
export const TRI_STATE_BOOLEAN = 'TriStateBoolean';
export const HOST_PORT_COLON_SPLIT = 'HostPortColonSplit';
export const NEWLINE_ONLY_LINE_SPLIT = 'NewlineOnlyLineSplit';
export const PAIR_SPLIT_DROPS_REST = 'PairSplitDropsRest';
export const DEFAULT_TIME_ZONE = 'DefaultTimeZone';
export const LEGACY_CALENDAR_API = 'LegacyCalendarApi';
export const SURROGATE_SPLITTING_CUT = 'SurrogateSplittingCut';
export const URI_CREATE_DYNAMIC = 'UriCreateDynamic';
export const UNBOUNDED_REACTIVE_FAN_OUT = 'UnboundedReactiveFanOut';
export const CONFIGURATION_READ_RULE = 'ConfigurationReadOutsideCompositionRoot';
export const UNORDERED_QUERY = 'UnorderedQuery';
export const UNBOUNDED_QUERY_ARRAY = 'UnboundedQueryArray';
export const UNQUOTED_REGEX_VALUE = 'UnquotedRegexValue';
export const PLAIN_TEXT_REGEX = 'PlainTextRegex';
export const TIME_UNIT_RULE = 'TimeUnitMismatch';

export const KOTLIN_SOURCE_RULE_NAMES: readonly string[] = [
  CHILD_OUTLIVES_RESOURCE_RULE,
  SUSPEND_CLEANUP_RULE,
  UNBOUNDED_FAN_OUT,
  UNBOUNDED_REACTIVE_FAN_OUT,
  UNSAFE_CAST_OPERATOR,
  LIST_USED_AS_SET,
  LINEAR_LOOKUP_IN_LOOP,
  REDUNDANT_STREAM_STEP,
  SORT_FOR_EXTREME,
  NULL_MAP_VALUE,
  CONFIGURATION_READ_RULE,
  FUTURE_WITHOUT_EXCEPTION,
  UNHANDLED_ROOT_COROUTINE,
  REACTOR_BLOCK_WITHOUT_TIMEOUT,
  UNBOUNDED_WAIT,
  HTTP_VALUE_CASE,
  HAND_SPLIT_HTTP_HEADER,
  CLEANUP_SKIPPED_ON_FAILURE,
  UNBOUNDED_COLLECTION_PROPERTY,
  CACHED_DEFERRED_KEEPS_FAILURE,
  PENDING_FUTURES_NOT_FAILED_ON_CLOSE,
  TIMER_NOT_STOPPED_ON_CLOSE,
  REPEATED_STRING_LITERAL,
  LOG_FORMAT_ARGUMENTS,
  LOG_EXCEPTION_FIRST,
  SIMPLER_BOOLEAN_LOGIC,
  OPERAND_SLIP,
  PROCESS_WAIT_WITHOUT_TIMEOUT,
  UNORDERED_QUERY,
  UNBOUNDED_QUERY_ARRAY,
  JVM_REGEX_RULES.part,
  JVM_REGEX_RULES.backtracking,
  UNQUOTED_REGEX_VALUE,
  PLAIN_TEXT_REGEX,
  CONSTANT_LOOKUP_IN_LOOP,
  REPEATED_CALL,
  UNCLOSED_INLINE_RESOURCE,
  LOG_STRING_CONCATENATION,
  SHELL_COMMAND,
  STANDARD_STREAM_OUTSIDE_ENTRY_POINT,
  CATCH_ONLY_LOGS_OR_RETURNS_DEFAULT,
  LOG_AND_RETHROW,
  BOOLEAN_FLAG_PARAMETER,
  MUTABLE_MODULE_STATE,
  GENERIC_TYPE_NAME,
  GENERIC_FILE_NAME,
  GENERIC_PACKAGE_NAME,
  GENERATED_ON_HAND_WRITTEN_CODE,
  JVM_SYNTHETIC_ON_HAND_WRITTEN_CODE,
  MUTATION_IGNORE_MARKER,
  COMMENTED_OUT_CODE,
  HARDCODED_SECRET,
  CREDENTIAL_LITERAL,
  SECRET_IN_LOG,
  TEST_CLASS_WITHOUT_TEST_CASES,
  DETACHED_TEST_CASE,
  TEST_HELPER_IN_SOURCE,
  HTTP_WITHOUT_TIMEOUT,
  UNSAFE_DESERIALIZATION,
  WEAK_HASH,
  TLS_VERIFICATION_OFF,
  SQL_STRING_BUILDING,
  COMPATIBILITY_SHIM,
  PARAMETER_MUTATION,
  TRI_STATE_BOOLEAN,
  HOST_PORT_COLON_SPLIT,
  NEWLINE_ONLY_LINE_SPLIT,
  PAIR_SPLIT_DROPS_REST,
  DEFAULT_TIME_ZONE,
  LEGACY_CALENDAR_API,
  TIME_UNIT_RULE,
  SURROGATE_SPLITTING_CUT,
  URI_CREATE_DYNAMIC,
];
