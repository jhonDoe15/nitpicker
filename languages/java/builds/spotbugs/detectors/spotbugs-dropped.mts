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

/**
 * Patterns `languages/java/gradle/security/exclude.xml` removes from every SpotBugs report. They are
 * never visible, so they count as covered: a detector that reports nothing else is omitted.
 */
export const FILTERED_PATTERNS: readonly string[] = [
  'SPRING_ENDPOINT',
  'JAXRS_ENDPOINT',
  'JAXWS_ENDPOINT',
  'STRUTS1_ENDPOINT',
  'STRUTS2_ENDPOINT',
  'TAPESTRY_ENDPOINT',
  'WICKET_ENDPOINT',
  'SERVLET_PARAMETER',
  'SERVLET_CONTENT_TYPE',
  'SERVLET_SERVER_NAME',
  'SERVLET_SESSION_ID',
  'SERVLET_QUERY_STRING',
  'SERVLET_HEADER',
  'SERVLET_HEADER_REFERER',
  'SERVLET_HEADER_USER_AGENT',
  'COOKIE_USAGE',
  'SPRING_CSRF_UNRESTRICTED_REQUEST_MAPPING',
  'SPRING_CSRF_PROTECTION_DISABLED',
];

/**
 * Patterns a `-medium` run never shows, because SpotBugs gives them priority 3 in every documented
 * shape. They count as covered. An entry needs a fixture per documented shape (engine/README.md).
 */
export const HIDDEN_AT_MEDIUM: readonly string[] = [];
