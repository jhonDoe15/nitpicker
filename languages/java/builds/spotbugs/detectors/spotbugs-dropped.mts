import { HIDDEN_MISMATCHES } from '../equality/spotbugs-covariant-placed.mts';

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

const OUTSIDE_ANALYSED_CODE: readonly string[] = [
  'CustomInjectionDetector',
  'DontAssertInstanceofInTests',
  'DontUseEnum',
  'InvalidJUnitTest',
  'JspSpringEvalDetector',
  'JstlExpressionWhiteLister',
  'JstlOutDetector',
  'PlayUnvalidatedRedirectDetector',
  'ScalaSensitiveDataExposureDetector',
  'Struts1EndpointDetector',
  'StrutsValidatorFormDetector',
  'TapestryEndpointDetector',
  'WicketEndpointDetector',
  'WicketXssComponentDetector',
  'XslTransformJspDetector',
  'XssTwirlDetector',
];

const DROPPED_NAMES: readonly string[] = [
  ...ANDROID,
  ...LEGACY_AND_NICHE,
  ...STYLE_AND_DECLARATIONS,
  ...OUTSIDE_ANALYSED_CODE,
];

/**
 * Detectors a default run no longer starts on SpotBugs, by the maintainers' decisions in #3024
 * (Android, legacy or niche frameworks, serialization declarations and style checks are dropped,
 * not ported) and #3041 (detectors that cannot fire on analysed code). An entry with no patterns
 * is omitted whenever the engine runs.
 */
export const DROPPED_DETECTORS: Readonly<Record<string, readonly string[]>> = Object.fromEntries(
  DROPPED_NAMES.map((name) => [name, []]),
);

/**
 * Patterns dropped by the same decision that SpotBugs still reports: `UnreadFields` stays for its other patterns,
 * and SpotBugs itself reports a `@SuppressFBWarnings` that matched no row, which every omitted detector causes.
 */
export const DROPPED_PATTERNS: readonly string[] = [
  'UUF_UNUSED_FIELD',
  'UUF_UNUSED_PUBLIC_OR_PROTECTED_FIELD',
  'US_USELESS_SUPPRESSION_ON_CLASS',
  'US_USELESS_SUPPRESSION_ON_FIELD',
  'US_USELESS_SUPPRESSION_ON_METHOD',
  'US_USELESS_SUPPRESSION_ON_METHOD_PARAMETER',
  'US_USELESS_SUPPRESSION_ON_PACKAGE',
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

const HIDDEN_AT_MEDIUM: readonly string[] = [
  'PA_PUBLIC_MUTABLE_OBJECT_ATTRIBUTE',
  'DM_FP_NUMBER_CTOR',
  'NM_CONFUSING',
  'DE_MIGHT_DROP',
  'MF_METHOD_MASKS_FIELD',
  ...HIDDEN_MISMATCHES,
];

const NEVER_SEEN: readonly string[] = ['GC_UNCHECKED_TYPE_IN_GENERIC_CALL'];

export const NEVER_SHOWN: readonly string[] = [
  ...FILTERED_PATTERNS,
  ...HIDDEN_AT_MEDIUM,
  ...NEVER_SEEN,
];

export const FILTERED_DETECTORS: Readonly<Record<string, readonly string[]>> = {
  CookieReadDetector: ['COOKIE_USAGE'],
  JaxRsEndpointDetector: ['JAXRS_ENDPOINT'],
  JaxWsEndpointDetector: ['JAXWS_ENDPOINT'],
  ServletEndpointDetector: [
    'SERVLET_CONTENT_TYPE',
    'SERVLET_HEADER',
    'SERVLET_HEADER_REFERER',
    'SERVLET_HEADER_USER_AGENT',
    'SERVLET_PARAMETER',
    'SERVLET_QUERY_STRING',
    'SERVLET_SERVER_NAME',
    'SERVLET_SESSION_ID',
  ],
  SpringCsrfProtectionDisabledDetector: ['SPRING_CSRF_PROTECTION_DISABLED'],
  SpringCsrfUnrestrictedRequestMappingDetector: ['SPRING_CSRF_UNRESTRICTED_REQUEST_MAPPING'],
  SpringMvcEndpointDetector: ['SPRING_ENDPOINT'],
  Struts2EndpointDetector: ['STRUTS2_ENDPOINT'],
};
