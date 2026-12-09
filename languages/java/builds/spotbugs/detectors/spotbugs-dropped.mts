const ANDROID: readonly string[] = [
  'AndroidSqlInjectionDetector',
  'BroadcastDetector',
  'ExternalFileAccessDetector',
  'GeolocationDetector',
  'WebViewJavascriptEnabledDetector',
  'WebViewJavascriptInterfaceDetector',
  'WorldWritableDetector',
];

const LEGACY_AND_NICHE: readonly string[] = [
  'AwsQueryInjectionDetector',
  'BadlyOverriddenAdapter',
  'DangerousPermissionCombination',
  'EnabledExtensionsInApacheXmlRpcDetector',
  'FindPotentialSecurityCheckBasedOnUntrustedSource',
  'FindVulnerableSecurityCheckMethods',
  'GroovyShellDetector',
  'LostLoggerDueToWeakReference',
  'NormalizationAfterValidationDetector',
  'OgnlInjectionDetector',
  'PebbleDetector',
  'PermissionsSuper',
  'ReflectionIncreaseAccessibility',
  'StdXmlTransformDetector',
  'XSSRequestWrapperDetector',
];

const STYLE_AND_DECLARATIONS: readonly string[] = [
  'CheckImmutableAnnotation',
  'CheckTypeQualifiers',
  'DontCatchIllegalMonitorStateException',
  'DontUseFloatsAsLoopCounters',
  'DuplicateBranches',
  'FinalizerNullsFields',
  'FindEmptySynchronizedBlock',
  'FindFinalizeInvocations',
  'FindMaskedFields',
  'FindRoughConstants',
  'FindUncalledPrivateMethods',
  'OverridingMethodsMustInvokeSuperDetector',
  'SerializableIdiom',
  'SuspiciousThreadInterrupted',
  'UncallableMethodOfAnonymousClass',
  'UnnecessaryEnvUsage',
  'UselessSuppressionDetector',
  'XMLFactoryBypass',
];

/**
 * Detectors a default run no longer starts on SpotBugs, by the maintainers' decision in #3024:
 * Android, legacy or niche frameworks, serialization declarations and style checks are dropped,
 * not ported. An entry with no patterns is omitted whenever the engine runs.
 */
export const DROPPED_DETECTORS: Readonly<Record<string, readonly string[]>> = Object.fromEntries(
  [...ANDROID, ...LEGACY_AND_NICHE, ...STYLE_AND_DECLARATIONS].map((name) => [name, []]),
);

/** Patterns of a detector that stays on SpotBugs, dropped by the same decision. */
export const DROPPED_PATTERNS: readonly string[] = [
  'UUF_UNUSED_FIELD',
  'UUF_UNUSED_PUBLIC_OR_PROTECTED_FIELD',
];
