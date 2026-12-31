import path from 'node:path';
import { writtenFile } from '../../../../../shared/engine/engine-run.mts';
import { CAST_PATTERNS } from '../casts/spotbugs-casts-placed.mts';
import { HANDLED_DETECTORS } from '../handled/spotbugs-handled-placed.mts';
import { COMPARATOR_DETECTORS } from '../equality/spotbugs-equality-placed.mts';
import {
  OBLIGATION_PATTERNS,
  OPEN_STREAM_PATTERNS,
  UNRELEASED_LOCK_PATTERNS,
} from '../resources/spotbugs-resources-placed.mts';
import {
  BOUND_PATTERNS,
  BOXING_PATTERNS,
  CALL_PATTERNS,
  INVOCATION_PATTERNS,
  NUMBER_PATTERNS,
  THREAD_PATTERNS,
  URL_PATTERNS,
} from '../spotbugs-dumb-placed.mts';
import { MUTABLE_STATIC_PATTERNS } from '../fields/spotbugs-fields-placed.mts';
import { STATIC_DETECTORS } from '../statics/spotbugs-statics-placed.mts';
import { PRACTICE_DETECTORS } from '../practice/spotbugs-practice-placed.mts';
import { RETURN_DETECTORS } from '../returns/spotbugs-returns-placed.mts';
import { TAIL_DETECTORS } from '../tail/spotbugs-tail-placed.mts';
import {
  DEAD_STORES,
  EXPOSE_PATTERNS,
  INCONSISTENT_SYNC_PATTERNS,
  LOCK_MONITORENTER,
  MISMATCHED_MONITOR,
  SELF_ASSIGNMENTS,
  SEQUENCE_ON_CONCURRENT,
  SHARED_WRITES,
  SLEEP_WITH_LOCK,
  STRING_CONCATENATION,
  SYNC_AND_NULL_CHECK,
  TWO_LOCK_WAIT,
  UNCHECKED_READS,
  UNINITIALIZED_READ,
  UNSAFE_RESOURCE_IN_THREAD,
  UNSYNC_GET,
  USELESS_CONDITIONS,
  USELESS_OBJECTS,
  UTIL_MONITORENTER,
  WRONG_MAP_ITERATOR,
} from '../spotbugs-patterns.mts';
import { VALUE_DETECTORS } from '../values/spotbugs-values-placed.mts';
import { DECLARED_DETECTORS } from '../declared/spotbugs-declared-placed.mts';
import {
  DROPPED_DETECTORS,
  DROPPED_PATTERNS,
  FILTERED_PATTERNS,
  HIDDEN_AT_MEDIUM,
} from './spotbugs-dropped.mts';

export const EXCLUDE_FILE = 'spotbugs-engine-exclude.xml';
const DROPPED_EXCLUDE_FILE = 'spotbugs-dropped-exclude.xml';
const HARD_CODE_PASSWORD = 'HARD_CODE_PASSWORD';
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
const DETECTORS: Readonly<Record<string, readonly string[]>> = {
  MultipleInstantiationsOfSingletons: [
    'SING_SINGLETON_GETTER_NOT_SYNCHRONIZED',
    'SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR',
    'SING_SINGLETON_IMPLEMENTS_CLONEABLE',
    'SING_SINGLETON_IMPLEMENTS_CLONE_METHOD',
    'SING_SINGLETON_IMPLEMENTS_SERIALIZABLE',
    'SING_SINGLETON_INDIRECTLY_IMPLEMENTS_CLONEABLE',
  ],
  CloneIdiom: ['CN_IDIOM', 'CN_IDIOM_NO_SUPER_CALL', 'CN_IMPLEMENTS_CLONE_BUT_NOT_CLONEABLE'],
  ConstructorThrow: ['CT_CONSTRUCTOR_THROW'],
  FindHiddenMethod: ['HSM_HIDING_METHOD'],
  FindNakedNotify: ['NN_NAKED_NOTIFY'],
  SharedVariableAtomicityDetector: SHARED_WRITES,
  AtomicityProblem: [SEQUENCE_ON_CONCURRENT],
  FindUnsyncGet: [UNSYNC_GET],
  FindSleepWithLockHeld: [SLEEP_WITH_LOCK],
  FindTwoLockWait: [TWO_LOCK_WAIT],
  FindMismatchedWaitOrNotify: MISMATCHED_MONITOR,
  SynchronizeAndNullCheckField: [SYNC_AND_NULL_CHECK],
  FindInconsistentSync2: INCONSISTENT_SYNC_PATTERNS,
  ResourceInMultipleThreadsDetector: [UNSAFE_RESOURCE_IN_THREAD],
  ReadReturnShouldBeChecked: UNCHECKED_READS,
  FindUninitializedGet: [UNINITIALIZED_READ],
  RedundantConditions: USELESS_CONDITIONS,
  ConfusionBetweenInheritedAndOuterMethod: ['IA_AMBIGUOUS_INVOCATION_OF_INHERITED_OR_OUTER_METHOD'],
  IteratorIdioms: ['IT_NO_SUCH_ELEMENT'],
  DefaultEncodingDetector: ['DM_DEFAULT_ENCODING'],
  FindUselessControlFlow: ['UCF_USELESS_CONTROL_FLOW', 'UCF_USELESS_CONTROL_FLOW_NEXT_LINE'],
  URLProblems: URL_PATTERNS,
  DumbMethodInvocations: INVOCATION_PATTERNS,
  DumbMethods: [
    ...BOXING_PATTERNS,
    ...THREAD_PATTERNS,
    ...NUMBER_PATTERNS,
    ...CALL_PATTERNS,
    ...BOUND_PATTERNS,
    'BC_EQUALS_METHOD_SHOULD_WORK_FOR_ALL_OBJECTS',
    'DMI_RANDOM_USED_ONLY_ONCE',
    'DMI_COLLECTION_OF_URLS',
  ],
  ...TAIL_DETECTORS,
  ...DECLARED_DETECTORS,
  ...COMPARATOR_DETECTORS,
  DontCatchNullPointerException: ['DCN_NULLPOINTER_EXCEPTION'],
  WrongMapIterator: [WRONG_MAP_ITERATOR],
  BooleanReturnNull: ['NP_BOOLEAN_RETURN_NULL'],
  ...VALUE_DETECTORS,
  ...RETURN_DETECTORS,
  StringConcatenation: [STRING_CONCATENATION],
  FindDeadLocalStores: DEAD_STORES,
  FindLocalSelfAssignment2: SELF_ASSIGNMENTS,
  FindUselessObjects: USELESS_OBJECTS,
  FindBadCast2: CAST_PATTERNS,
  FindUnreleasedLock: UNRELEASED_LOCK_PATTERNS,
  FindOpenStream: OPEN_STREAM_PATTERNS,
  FindUnsatisfiedObligation: OBLIGATION_PATTERNS,
  FindJSR166LockMonitorenter: [LOCK_MONITORENTER, UTIL_MONITORENTER, 'JML_JSR166_CALLING_WAIT_RATHER_THAN_AWAIT'],
  VolatileUsage: ['VO_VOLATILE_INCREMENT', 'VO_VOLATILE_REFERENCE_TO_ARRAY'],
  SwitchFallthrough: [
    'SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH',
    'SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH_TO_THROW',
    'SF_SWITCH_FALLTHROUGH',
    'SF_SWITCH_NO_DEFAULT',
  ],
  MutableStaticFields: MUTABLE_STATIC_PATTERNS,
  FindReturnRef: EXPOSE_PATTERNS,
  LdapInjectionDetector: ['LDAP_INJECTION'],
  XssServletDetector: ['XSS_SERVLET'],
  XssJspDetector: ['XSS_JSP_PRINT', 'XSS_SERVLET'],
  JspIncludeDetector: ['JSP_INCLUDE'],
  HttpResponseSplittingDetector: ['HTTP_RESPONSE_SPLITTING'],
  ObjectDeserializationDetector: ['OBJECT_DESERIALIZATION'],
  ReDosDetector: ['REDOS'],
  RedosAnnotationDetector: ['REDOS'],
  SamlIgnoreCommentsDetector: ['SAML_IGNORE_COMMENTS'],
  CipherWithNoIntegrityDetector: ['ECB_MODE', 'PADDING_ORACLE', 'CIPHER_INTEGRITY'],
  CustomMessageDigestDetector: ['CUSTOM_MESSAGE_DIGEST'],
  DesUsageDetector: ['DES_USAGE'],
  HashUnsafeEqualsDetector: ['UNSAFE_HASH_EQUALS'],
  InsufficientKeySizeBlowfishDetector: ['BLOWFISH_KEY_SIZE'],
  InsufficientKeySizeRsaDetector: ['RSA_KEY_SIZE'],
  NullCipherDetector: ['NULL_CIPHER'],
  RsaNoPaddingDetector: ['RSA_NO_PADDING'],
  StaticIvDetector: ['STATIC_IV'],
  WeakMessageDigestDetector: ['WEAK_MESSAGE_DIGEST_MD5', 'WEAK_MESSAGE_DIGEST_SHA1'],
  HazelcastSymmetricEncryptionDetector: ['HAZELCAST_SYMMETRIC_ENCRYPTION'],
  BadHexadecimalConversionDetector: ['BAD_HEXA_CONVERSION'],
  PredictableRandomDetector: ['PREDICTABLE_RANDOM', 'PREDICTABLE_RANDOM_SCALA'],
  XxeDetector: ['XXE_SAXPARSER', 'XXE_XMLREADER', 'XXE_DOCUMENT', 'XXE_XPATH'],
  SchemaFactoryDetector: ['XXE_SCHEMA_FACTORY'],
  TransformerFactoryDetector: ['XXE_DTD_TRANSFORM_FACTORY', 'XXE_XSLT_TRANSFORM_FACTORY'],
  ValidatorDetector: ['XXE_VALIDATOR'],
  XmlStreamReaderDetector: ['XXE_XMLSTREAMREADER'],
  XmlDecoderDetector: ['XML_DECODER'],
  WeakTLSDetector: ['DEFAULT_HTTP_CLIENT', 'SSL_CONTEXT'],
  WeakTrustManagerDetector: ['WEAK_TRUST_MANAGER', 'WEAK_HOSTNAME_VERIFIER'],
  UnencryptedSocketDetector: ['UNENCRYPTED_SOCKET'],
  UnencryptedServerSocketDetector: ['UNENCRYPTED_SERVER_SOCKET'],
  CookieFlagsDetector: ['INSECURE_COOKIE', 'HTTPONLY_COOKIE'],
  PersistentCookieDetector: ['COOKIE_PERSISTENT'],
  CommandInjectionDetector: ['COMMAND_INJECTION', 'SCALA_COMMAND_INJECTION'],
  PathTraversalDetector: ['PATH_TRAVERSAL_IN', 'PATH_TRAVERSAL_OUT', 'SCALA_PATH_TRAVERSAL_IN'],
  SqlInjectionDetector: [
    'SQL_INJECTION',
    'SQL_INJECTION_VERTX',
    'SQL_INJECTION_TURBINE',
    'SQL_INJECTION_HIBERNATE',
    'SQL_INJECTION_JDO',
    'SQL_INJECTION_JPA',
    'SQL_INJECTION_JDBC',
    'SQL_INJECTION_SPRING_JDBC',
    'SCALA_SQL_INJECTION_SLICK',
    'SCALA_SQL_INJECTION_ANORM',
  ],
  SpelViewDetector: ['SPEL_INJECTION'],
  SSRFDetector: ['URLCONNECTION_SSRF_FD'],
  SslDisablerDetector: ['WEAK_TRUST_MANAGER', 'WEAK_HOSTNAME_VERIFIER'],
  XssMvcApiDetector: ['SCALA_XSS_MVC_API'],
  ScriptInjectionDetector: [
    'SCRIPT_ENGINE_INJECTION',
    'SPEL_INJECTION',
    'EL_INJECTION',
    'SEAM_LOG_INJECTION',
    'OGNL_INJECTION',
  ],
  FileDisclosureDetector: ['STRUTS_FILE_DISCLOSURE', 'SPRING_FILE_DISCLOSURE', 'REQUESTDISPATCHER_FILE_DISCLOSURE'],
  LdapEntryPoisoningDetector: ['LDAP_ENTRY_POISONING'],
  CrlfLogInjectionDetector: ['CRLF_INJECTION_LOGS'],
  XPathInjectionDetector: ['XPATH_INJECTION'],
  ExternalConfigurationControlDetector: ['EXTERNAL_CONFIG_CONTROL'],
  SmtpHeaderInjectionDetector: ['SMTP_HEADER_INJECTION'],
  HttpParameterPollutionDetector: ['HTTP_PARAMETER_POLLUTION'],
  BeanInjectionDetector: ['BEAN_PROPERTY_INJECTION'],
  FormatStringManipulationDetector: ['FORMAT_STRING_MANIPULATION'],
  TrustBoundaryViolationAttributeDetector: ['TRUST_BOUNDARY_VIOLATION'],
  TrustBoundaryViolationValueDetector: ['TRUST_BOUNDARY_VIOLATION'],
  ConstantPasswordDetector: [HARD_CODE_PASSWORD, 'HARD_CODE_KEY'],
  IntuitiveHardcodePasswordDetector: [HARD_CODE_PASSWORD],
  HardcodePasswordInMapDetector: [HARD_CODE_PASSWORD],
  HardcodedPasswordEqualsDetector: [HARD_CODE_PASSWORD],
  JschPasswordDetector: [HARD_CODE_PASSWORD],
  GoogleApiKeyDetector: [HARD_CODE_PASSWORD],
  KotlinHardcodedPasswordEqualsDetector: [HARD_CODE_PASSWORD],
  KotlinHardcodePasswordInMapDetector: [HARD_CODE_PASSWORD],
  RuntimeExceptionCapture: ['REC_CATCH_EXCEPTION'],
  EsapiEncryptorDetector: ['ESAPI_ENCRYPTOR'],
  InsecureSmtpSslDetector: ['INSECURE_SMTP_SSL'],
  PermissiveCORSDetector: ['PERMISSIVE_CORS'],
  CorsRegistryCORSDetector: ['PERMISSIVE_CORS'],
  XmlInjectionDetector: ['POTENTIAL_XML_INJECTION'],
  ...HANDLED_DETECTORS,
  TDesUsageDetector: ['TDES_USAGE'],
  ...PRACTICE_DETECTORS,
  ...STATIC_DETECTORS,
  UnvalidatedRedirectDetector: ['UNVALIDATED_REDIRECT'],
  UrlRewritingDetector: ['URL_REWRITING'],
  FindPublicAttributes: [
    'PA_PUBLIC_PRIMITIVE_ATTRIBUTE',
    'PA_PUBLIC_ARRAY_ATTRIBUTE',
    'PA_PUBLIC_MUTABLE_OBJECT_ATTRIBUTE',
  ],
  LoadOfKnownNullValue: ['NP_LOAD_OF_KNOWN_NULL_VALUE'],
  NoteUnconditionalParamDerefs: [
    'NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT',
    'NP_PARAMETER_MUST_BE_NONNULL_BUT_MARKED_AS_NULLABLE',
  ],
  CheckRelaxingNullnessAnnotation: [
    'NP_METHOD_PARAMETER_TIGHTENS_ANNOTATION',
    'NP_METHOD_RETURN_RELAXING_ANNOTATION',
  ],
  ...DROPPED_DETECTORS,
  ...FILTERED_DETECTORS,
};

export function omittedDetectorNames(patterns: readonly string[]): string[] {
  return omittedDetectors(patterns).map(([detector]) => detector);
}

function omittedDetectors(patterns: readonly string[]): [string, readonly string[]][] {
  const covered = new Set([
    ...patterns,
    ...DROPPED_PATTERNS,
    ...FILTERED_PATTERNS,
    ...HIDDEN_AT_MEDIUM,
  ]);
  return Object.entries(DETECTORS).filter(([, reported]) =>
    reported.every((pattern) => covered.has(pattern)),
  );
}

function excludeFilter(patterns: readonly string[]): string {
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<FindBugsFilter>',
    '  <Match>',
    `    <Bug pattern="${patterns.join(',')}"/>`,
    '  </Match>',
    '</FindBugsFilter>',
    '',
  ].join('\n');
}

function argumentsWith(file: string, patterns: readonly string[]): string[] {
  const omitted = omittedDetectors(patterns);
  const skipped = new Set(omitted.flatMap(([, reported]) => reported));
  const excluded = [...patterns, ...DROPPED_PATTERNS].filter((pattern) => !skipped.has(pattern));
  return [
    '-omitVisitors',
    omitted.map(([detector]) => detector).join(','),
    '-exclude',
    writtenFile(file, excludeFilter(excluded)),
  ];
}

export function spotbugsArgumentsFor(reportDir: string, patterns: readonly string[]): string[] {
  return argumentsWith(path.join(reportDir, EXCLUDE_FILE), patterns);
}

export function spotbugsDroppedArguments(reportDir: string): string[] {
  return argumentsWith(path.join(reportDir, DROPPED_EXCLUDE_FILE), []);
}
