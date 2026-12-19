import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { EngineEnvironment as Environment } from '../../../../../shared/engine/engine-run.mts';
import { omittedDetectorNames, spotbugsArgumentsFor } from './spotbugs-detectors.mts';

export const SPOTBUGS_SARIF = 'spotbugs.sarif';
const SPOTBUGS_DETECTORS_VARIABLE = 'NITPICKER_SPOTBUGS_DETECTORS';
const SPOTBUGS_JVM_VARIABLE = 'NITPICKER_SPOTBUGS_JVM';

export const SPOTBUGS_PLAN: readonly string[] = [
  'NoteSuppressedWarnings,FindBugsSummaryStats,OverridingEqualsNotSymmetrical,',
  'EqualsOperandShouldHaveClassCompatibleWithThis,FieldItemSummary,',
  'FunctionsThatMightBeMistakenForProcedures,NoteAnnotationRetention,',
  'NoteDirectlyRelevantTypeQualifiers,BuildObligationPolicyDatabase,NoteJCIPAnnotation,',
  'Methods,ReflectiveClasses,CalledMethods,FindNoSideEffectMethods,',
  'BuildStringPassthruGraph,NoteCheckReturnValueAnnotations,ExplicitSerialization,',
  'BuildAccessMethodsDatabase,FindUseOfNonSerializableValue,NoteNonnullReturnValues,',
  'NoteUnconditionalParamDerefs,UnreadFields,',
  'ReadOfInstanceFieldInMethodInvokedByConstructorInSuperclass,FindUninitializedGet,',
  'FindMaskedFields,DontIgnoreResultOfPutIfAbsent,FindNullDeref,',
  'PredictableRandomDetector,ServletEndpointDetector,CookieReadDetector,',
  'CookieFlagsDetector,PathTraversalDetector,CommandInjectionDetector,',
  'WeakFilenameUtilsMethodDetector,WeakTrustManagerDetector,JaxWsEndpointDetector,',
  'JaxRsEndpointDetector,TapestryEndpointDetector,WicketEndpointDetector,',
  'WeakMessageDigestDetector,WeakTLSDetector,CustomMessageDigestDetector,',
  'FileUploadFilenameDetector,ReDosDetector,RedosAnnotationDetector,XxeDetector,',
  'TransformerFactoryDetector,SchemaFactoryDetector,XmlStreamReaderDetector,',
  'ValidatorDetector,XPathInjectionDetector,Struts1EndpointDetector,',
  'Struts2EndpointDetector,SpringMvcEndpointDetector,',
  'SpringCsrfProtectionDisabledDetector,SpringCsrfUnrestrictedRequestMappingDetector,',
  'CustomInjectionDetector,SqlInjectionDetector,AndroidSqlInjectionDetector,',
  'BadHexadecimalConversionDetector,HazelcastSymmetricEncryptionDetector,',
  'NullCipherDetector,UnencryptedSocketDetector,UnencryptedServerSocketDetector,',
  'DesUsageDetector,TDesUsageDetector,RsaNoPaddingDetector,ConstantPasswordDetector,',
  'GoogleApiKeyDetector,HardcodePasswordInMapDetector,',
  'IntuitiveHardcodePasswordDetector,HardcodedPasswordEqualsDetector,',
  'HashUnsafeEqualsDetector,KotlinHardcodedPasswordEqualsDetector,',
  'StrutsValidatorFormDetector,XSSRequestWrapperDetector,',
  'InsufficientKeySizeBlowfishDetector,InsufficientKeySizeRsaDetector,',
  'UnvalidatedRedirectDetector,XssJspDetector,XssServletDetector,JspIncludeDetector,',
  'JspSpringEvalDetector,JstlOutDetector,XslTransformJspDetector,',
  'StdXmlTransformDetector,XmlDecoderDetector,StaticIvDetector,',
  'CipherWithNoIntegrityDetector,EsapiEncryptorDetector,ScriptInjectionDetector,',
  'OgnlInjectionDetector,SpelViewDetector,GroovyShellDetector,',
  'HttpResponseSplittingDetector,CrlfLogInjectionDetector,',
  'ExternalConfigurationControlDetector,ExternalFileAccessDetector,BroadcastDetector,',
  'WorldWritableDetector,GeolocationDetector,WebViewJavascriptEnabledDetector,',
  'WebViewJavascriptInterfaceDetector,ObjectDeserializationDetector,',
  'UnsafeJacksonDeserializationDetector,DeserializationGadgetDetector,',
  'TrustBoundaryViolationAttributeDetector,TrustBoundaryViolationValueDetector,',
  'PlayUnvalidatedRedirectDetector,SslDisablerDetector,',
  'ScalaSensitiveDataExposureDetector,SSRFDetector,XssMvcApiDetector,XssTwirlDetector,',
  'VelocityDetector,FreemarkerDetector,PebbleDetector,LdapInjectionDetector,',
  'AnonymousLdapDetector,LdapEntryPoisoningDetector,PermissiveCORSDetector,',
  'PersistentCookieDetector,UrlRewritingDetector,InsecureSmtpSslDetector,',
  'AwsQueryInjectionDetector,BeanInjectionDetector,FileDisclosureDetector,',
  'FormatStringManipulationDetector,HttpParameterPollutionDetector,',
  'SmtpHeaderInjectionDetector,SpringUnvalidatedRedirectDetector,',
  'SpringEntityLeakDetector,CorsRegistryCORSDetector,SamlIgnoreCommentsDetector,',
  'PotentialValueTracker,JstlExpressionWhiteLister,ErrorMessageExposureDetector,',
  'KotlinHardcodePasswordInMapDetector,EnabledExtensionsInApacheXmlRpcDetector,',
  'WicketXssComponentDetector,OverlyPermissiveFilePermissionDetector,',
  'SuspiciousCommandDetector,JschPasswordDetector,ImproperHandlingUnicodeDetector,',
  'ModificationAfterValidationDetector,NormalizationAfterValidationDetector,',
  'DangerousPermissionCombination,XmlInjectionDetector,',
  'OverridingMethodsMustInvokeSuperDetector,FindRoughConstants,',
  'UselessSuppressionDetector,SynchronizeAndNullCheckField,',
  'InitializeNonnullFieldsInConstructor,BooleanReturnNull,OptionalReturnNull,',
  'ConfusionBetweenInheritedAndOuterMethod,SynchronizationOnSharedBuiltinConstant,',
  'SynchronizeOnClassLiteralNotGetClass,InfiniteRecursiveLoop,InfiniteLoop,',
  'VolatileUsage,InheritanceUnsafeGetResource,DoInsideDoPrivileged,',
  'HugeSharedStringConstants,FinalizerNullsFields,MutableEnum,InconsistentAnnotations,',
  'RepeatedConditionals,RedundantConditions,FormatStringChecker,',
  'DateFormatStringChecker,LostLoggerDueToWeakReference,CheckImmutableAnnotation,',
  'DontCatchIllegalMonitorStateException,CloneIdiom,ComparatorIdiom,',
  'FindFieldSelfAssignment,FindSelfComparison,FindSelfComparison2,DroppedException,',
  'LoadOfKnownNullValue,DumbMethodInvocations,URLProblems,DumbMethods,',
  'NumberConstructor,FindSqlInjection,FindDoubleCheck,FindFinalizeInvocations,',
  'FindHEmismatch,FindNakedNotify,FindReturnRef,FindRunInvocations,SwitchFallthrough,',
  'FindSpinLoop,FindNonShortCircuit,FindTwoLockWait,FindUnconditionalWait,DontUseEnum,',
  'FindUnsyncGet,InitializationChain,IteratorIdioms,PreferZeroLengthArrays,',
  'SynchronizingOnContentsOfFieldToProtectField,MutableLock,FindUselessObjects,',
  'MutableStaticFields,Naming,ReadReturnShouldBeChecked,SerializableIdiom,',
  'StartInConstructor,FindBadForLoop,WaitInLoop,FindComparatorProblems,',
  'FindNullDerefsInvolvingNonShortCircuitEvaluation,FindOpenStream,',
  'FindUselessControlFlow,FindUnreleasedLock,FindRefComparison,',
  'FindMismatchedWaitOrNotify,FindEmptySynchronizedBlock,FindInconsistentSync2,',
  'FindLocalSelfAssignment2,IncompatMask,LazyInit,FindJSR166LockMonitorenter,',
  'FindUncalledPrivateMethods,UncallableMethodOfAnonymousClass,StringConcatenation,',
  'InvalidJUnitTest,BadlyOverriddenAdapter,BadResultSetAccess,SuperfluousInstanceOf,',
  'SuspiciousThreadInterrupted,FindDeadLocalStores,WrongMapIterator,',
  'InstantiateStaticClass,RuntimeExceptionCapture,DontCatchNullPointerException,',
  'FindFloatEquality,FindUnsatisfiedObligation,UnnecessaryMath,RedundantInterfaces,',
  'MultithreadedInstanceAccess,BadUseOfReturnValue,MethodReturnCheck,',
  'IDivResultCastToDouble,FindBadCast2,BadSyntaxForRegularExpression,VarArgsProblems,',
  'FindPuzzlers,IntCast2LongAsInstant,FindSleepWithLockHeld,DuplicateBranches,',
  'XMLFactoryBypass,ConfusedInheritance,QuestionableBooleanAssignment,',
  'AppendingToAnObjectOutputStream,FindUnrelatedTypesInGenericContainer,',
  'StaticCalendarDetector,CheckTypeQualifiers,CrossSiteScripting,AtomicityProblem,',
  'ResourceInMultipleThreadsDetector,DefaultEncodingDetector,',
  'CheckRelaxingNullnessAnnotation,DontAssertInstanceofInTests,FindBadEndOfStreamCheck,',
  'ReflectionIncreaseAccessibility,FindOverridableMethodCall,ConstructorThrow,',
  'FindInstanceLockOnSharedStaticData,DontUseFloatsAsLoopCounters,ThrowingExceptions,',
  'PermissionsSuper,FindPotentialSecurityCheckBasedOnUntrustedSource,',
  'FindAssertionsWithSideEffects,FindPublicAttributes,',
  'FindVulnerableSecurityCheckMethods,FindArgumentAssertions,UnnecessaryEnvUsage,',
  'MultipleInstantiationsOfSingletons,SharedVariableAtomicityDetector,FindHiddenMethod',
]
  .join('')
  .split(',');

const EMPTY_SPOTBUGS_SARIF = JSON.stringify({
  version: '2.1.0',
  runs: [{ tool: { driver: { name: 'SpotBugs', rules: [] } }, results: [] }],
});

function enabledDetectors(environment: Environment): readonly string[] {
  const named = (environment[SPOTBUGS_DETECTORS_VARIABLE] ?? '').trim();
  return named === '' ? SPOTBUGS_PLAN : named.split(',').map((name) => name.trim());
}

/**
 * Early passes that report nothing and only feed the detectors after them. They run while any
 * reporting detector does, and never keep SpotBugs running on their own.
 */
export const SILENT_PASSES: readonly string[] = [
  'FindNoSideEffectMethods',
  'FieldItemSummary',
  'NoteDirectlyRelevantTypeQualifiers',
  'FunctionsThatMightBeMistakenForProcedures',
  'BuildObligationPolicyDatabase',
  'CalledMethods',
  'BuildAccessMethodsDatabase',
  'BuildStringPassthruGraph',
  'ExplicitSerialization',
  'NoteSuppressedWarnings',
  'FindBugsSummaryStats',
  'NoteAnnotationRetention',
  'NoteJCIPAnnotation',
  'Methods',
  'NoteCheckReturnValueAnnotations',
  'NoteNonnullReturnValues',
  'ReflectiveClasses',
  'PotentialValueTracker',
];

export function detectorsLeft(
  patterns: readonly string[],
  environment: Environment,
): readonly string[] {
  const omitted = new Set([...omittedDetectorNames(patterns), ...SILENT_PASSES]);
  return enabledDetectors(environment).filter((name) => !omitted.has(name));
}

/**
 * Whether the run keeps the SpotBugs JVM for the detectors the engine has not rebuilt. By default
 * it does not (#4499): the engine's patterns are the SpotBugs findings. Any value of
 * `NITPICKER_SPOTBUGS_JVM` keeps it.
 */
export function keepsSpotbugsJvm(environment: Environment): boolean {
  return (environment[SPOTBUGS_JVM_VARIABLE] ?? '').trim() !== '';
}

export function spotbugsLeft(patterns: readonly string[], environment: Environment): boolean {
  return keepsSpotbugsJvm(environment) && detectorsLeft(patterns, environment).length > 0;
}

export function writtenEmptySpotbugsReport(reportDir: string): void {
  mkdirSync(reportDir, { recursive: true });
  writeFileSync(path.join(reportDir, SPOTBUGS_SARIF), EMPTY_SPOTBUGS_SARIF);
}

/**
 * The arguments that keep SpotBugs off what the engine reported. `NITPICKER_SPOTBUGS_DETECTORS`
 * narrows the enabled detectors to a comma list, for tests. When nothing is left for SpotBugs
 * it writes an empty SpotBugs report instead and returns no arguments: the build sees the report
 * and does not start SpotBugs.
 */
export function spotbugsArgumentsLeft(
  reportDir: string,
  patterns: readonly string[],
  environment: Environment,
): string[] {
  if (spotbugsLeft(patterns, environment)) {
    return spotbugsArgumentsFor(reportDir, patterns);
  }
  writtenEmptySpotbugsReport(reportDir);
  return [];
}
