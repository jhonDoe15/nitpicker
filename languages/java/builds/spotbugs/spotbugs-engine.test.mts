import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { buildWideOf } from '../../../../shared/engine/module/module-settings.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import {
  NO_ENGINE_REASON,
  noJdkReason,
} from '../../../../shared/engine/notices/engine-notices.mts';
import {
  engineFolders,
  engineWriting,
  SPOTBUGS_NOTICE,
  type Started,
} from '../test-support/engine-writing.mts';
import { flagValue, runSetting } from '../test-support/engine-flags.mts';
import {
  ON_ENGINE,
  SPOTBUGS_ENGINE_SARIF,
  spotbugsPlanOf,
  startSpotbugsOnEngine,
  type SpotbugsEnginePlan,
} from './spotbugs-engine.mts';
import {
  EXCLUDE_FILE,
  spotbugsArgumentsFor,
  spotbugsDroppedArguments,
} from './detectors/spotbugs-detectors.mts';
import { DROPPED_PATTERNS } from './detectors/spotbugs-dropped.mts';
import { ALWAYS_OMITTED } from './test-support/always-omitted.mts';
import { lombokPlanOf, processorPlanOf } from './test-support/processor-plans.mts';
import { finishedSpotbugsRun } from './test-support/finished-run.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-engine-');

const environment = { NITPICKER_ENGINE: process.execPath, NITPICKER_SPOTBUGS_JVM: '1' };

function noticeIn({ reportDir }: { readonly reportDir: string }): unknown {
  const file = path.join(reportDir, 'engine-notice-spotbugs.json');
  return existsSync(file) ? parseJson(readFileSync(file, 'utf8')) : undefined;
}
const skipped = (reason: string) => ({ ...SPOTBUGS_NOTICE, reason, failed: false });
const UNRESOLVED_RELEASE = `\${java.version}`;
const RETURNED = 'p.A.get() may expose internal representation by returning A.date';
const THROWN =
  'Exception thrown in class p.A at new p.A() will leave the constructor. The object under construction ' +
  'remains partially initialized and may be vulnerable to Finalizer attacks.';

function planIn(processorPath: readonly string[] = []): SpotbugsEnginePlan {
  const root = projectWith({});
  const { reportDir, javaHome } = engineFolders(root);
  return {
    reportDir,
    sources: [path.join(root, 'src/p/A.java')],
    classpath: ['/lib/classes'],
    processorPath,
    runsProcessors: false,
    analyzeGenerated: false,
    javaHome,
  };
}

function lombokPlanIn(version: string | undefined, extra: object = {}): SpotbugsEnginePlan {
  return lombokPlanOf(planIn(), version, extra);
}

function processorPlanIn(): SpotbugsEnginePlan {
  return processorPlanOf(planIn());
}

function finding(rule: string, message: string): Record<string, unknown> {
  return { file: '/src/p/A.java', rule, line: 4, column: 1, message };
}

function sarifResults(plan: SpotbugsEnginePlan): readonly unknown[] {
  const sarif = parseJson(readFileSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF), 'utf8'));
  return listOf(fieldOf(listOf(fieldOf(sarif, 'runs'))[0], 'results'));
}

describe('finishedSpotbugsRun', () => {
  it('runs the rebuilt patterns and leaves SpotBugs the rest', () => {
    const plan = planIn();
    const started: Started[] = [];

    const added = finishedSpotbugsRun(plan, environment, {
      run: engineWriting(
        { findings: [finding('EI_EXPOSE_REP', RETURNED), finding('CT_CONSTRUCTOR_THROW', THROWN)] },
        started,
      ),
    });

    expect(added.slice(0, 3)).toStrictEqual([
      '-omitVisitors',
      `MultipleInstantiationsOfSingletons,CloneIdiom,ConstructorThrow,FindHiddenMethod,FindNakedNotify,SharedVariableAtomicityDetector,AtomicityProblem,FindUnsyncGet,FindSleepWithLockHeld,FindTwoLockWait,FindMismatchedWaitOrNotify,SynchronizeAndNullCheckField,ResourceInMultipleThreadsDetector,ReadReturnShouldBeChecked,FindUninitializedGet,RedundantConditions,ConfusionBetweenInheritedAndOuterMethod,IteratorIdioms,DefaultEncodingDetector,FindUselessControlFlow,URLProblems,DumbMethodInvocations,DumbMethods,IDivResultCastToDouble,FindUnconditionalWait,RepeatedConditionals,WaitInLoop,StartInConstructor,MutableEnum,FindDoubleCheck,FindFloatEquality,FindNonShortCircuit,StaticCalendarDetector,FindFieldSelfAssignment,FindOverridableMethodCall,FindSelfComparison,FindSelfComparison2,ThrowingExceptions,PreferZeroLengthArrays,RedundantInterfaces,DateFormatStringChecker,ComparatorIdiom,FindComparatorProblems,EqualsOperandShouldHaveClassCompatibleWithThis,FindRefComparison,FindHEmismatch,FindUnrelatedTypesInGenericContainer,OverridingEqualsNotSymmetrical,DontCatchNullPointerException,WrongMapIterator,BooleanReturnNull,AppendingToAnObjectOutputStream,BadResultSetAccess,SynchronizeOnClassLiteralNotGetClass,VarArgsProblems,OptionalReturnNull,FindBadEndOfStreamCheck,FindBadForLoop,QuestionableBooleanAssignment,DontIgnoreResultOfPutIfAbsent,FormatStringChecker,StringConcatenation,FindDeadLocalStores,FindLocalSelfAssignment2,FindUselessObjects,FindBadCast2,FindUnreleasedLock,FindOpenStream,FindUnsatisfiedObligation,FindJSR166LockMonitorenter,VolatileUsage,SwitchFallthrough,MutableStaticFields,FindReturnRef,LdapInjectionDetector,XssServletDetector,XssJspDetector,JspIncludeDetector,HttpResponseSplittingDetector,ObjectDeserializationDetector,ReDosDetector,SamlIgnoreCommentsDetector,CipherWithNoIntegrityDetector,CustomMessageDigestDetector,DesUsageDetector,HashUnsafeEqualsDetector,InsufficientKeySizeBlowfishDetector,InsufficientKeySizeRsaDetector,NullCipherDetector,RsaNoPaddingDetector,StaticIvDetector,WeakMessageDigestDetector,HazelcastSymmetricEncryptionDetector,BadHexadecimalConversionDetector,PredictableRandomDetector,XxeDetector,SchemaFactoryDetector,TransformerFactoryDetector,ValidatorDetector,XmlStreamReaderDetector,XmlDecoderDetector,WeakTLSDetector,WeakTrustManagerDetector,UnencryptedSocketDetector,UnencryptedServerSocketDetector,CookieFlagsDetector,PersistentCookieDetector,CommandInjectionDetector,PathTraversalDetector,SqlInjectionDetector,SSRFDetector,ScriptInjectionDetector,FileDisclosureDetector,LdapEntryPoisoningDetector,CrlfLogInjectionDetector,XPathInjectionDetector,ExternalConfigurationControlDetector,SmtpHeaderInjectionDetector,HttpParameterPollutionDetector,BeanInjectionDetector,FormatStringManipulationDetector,TrustBoundaryViolationAttributeDetector,TrustBoundaryViolationValueDetector,ConstantPasswordDetector,IntuitiveHardcodePasswordDetector,HardcodePasswordInMapDetector,HardcodedPasswordEqualsDetector,JschPasswordDetector,RuntimeExceptionCapture,EsapiEncryptorDetector,InsecureSmtpSslDetector,PermissiveCORSDetector,CorsRegistryCORSDetector,XmlInjectionDetector,ImproperHandlingUnicodeDetector,ErrorMessageExposureDetector,AnonymousLdapDetector,UnsafeJacksonDeserializationDetector,WeakFilenameUtilsMethodDetector,FileUploadFilenameDetector,DeserializationGadgetDetector,ModificationAfterValidationDetector,VelocityDetector,FreemarkerDetector,SpringUnvalidatedRedirectDetector,SpringEntityLeakDetector,OverlyPermissiveFilePermissionDetector,SuspiciousCommandDetector,RedosAnnotationDetector,SpelViewDetector,SslDisablerDetector,XssMvcApiDetector,GoogleApiKeyDetector,KotlinHardcodedPasswordEqualsDetector,KotlinHardcodePasswordInMapDetector,TDesUsageDetector,FindArgumentAssertions,FindAssertionsWithSideEffects,ConfusedInheritance,InheritanceUnsafeGetResource,NumberConstructor,LazyInit,FindInstanceLockOnSharedStaticData,Naming,InitializationChain,FindMaskedFields,DroppedException,UnvalidatedRedirectDetector,UrlRewritingDetector,FindPublicAttributes,LoadOfKnownNullValue,NoteUnconditionalParamDerefs,CheckRelaxingNullnessAnnotation,${ALWAYS_OMITTED}`,
      '-exclude',
    ]);
    expect(sarifResults(plan).map((result) => fieldOf(result, 'ruleId'))).toStrictEqual([
      'EI_EXPOSE_REP',
      'CT_CONSTRUCTOR_THROW',
    ]);
    const [start] = started;
    expect(start?.argumentList.slice(0, 6)).toStrictEqual([
      '--files',
      path.join(plan.reportDir, 'spotbugs-engine-sources.txt'),
      '--rules',
      '_SpotBugs',
      '--classpath',
      path.join(plan.reportDir, 'spotbugs-engine-classpath.txt'),
    ]);
    expect(runSetting(start?.argumentList, 'spotbugs-only')).toBe(ON_ENGINE.join(','));
    expect(buildWideOf(start?.argumentList ?? [])).toStrictEqual([['--jdk', plan.javaHome]]);
    expect(readFileSync(path.join(plan.reportDir, 'spotbugs-engine-sources.txt'), 'utf8')).toBe(
      `${plan.sources[0] ?? ''}\n`,
    );
  });

  it.each([
    [
      'the engine fails',
      () => ({ status: 3, stdout: '', stderr: 'broken' }),
      'the engine failed: broken',
    ],
    [
      'a finding cannot be read',
      engineWriting({ findings: [finding('CT_CONSTRUCTOR_THROW', 'odd')] }),
      'the engine failed: the engine wrote a CT_CONSTRUCTOR_THROW finding nitpicker cannot read: odd',
    ],
  ])(
    'leaves SpotBugs only its own patterns, with an empty engine report and a notice, when %s',
    (_, run, reason) => {
      const plan = planIn();
      const lines: string[] = [];

      const added = finishedSpotbugsRun(plan, environment, {
        run,
        log: { write: (text: string) => lines.push(text) },
      });

      expect(added).toStrictEqual(spotbugsArgumentsFor(plan.reportDir, ON_ENGINE));
      expect(sarifResults(plan)).toStrictEqual([]);
      expect(noticeIn(plan)).toEqual({ ...SPOTBUGS_NOTICE, reason, failed: true });
      expect(lines.join('')).toMatch(
        /^nitpicker: the engine did not run its SpotBugs patterns, and SpotBugs does not run them: .+\n$/u,
      );
    },
  );

  it('starts no engine and writes a notice when it is off or the JDK has no jmods', () => {
    const plan = planIn();
    writeFileSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF), '{}');
    const started: Started[] = [];
    const run = engineWriting({ findings: [] }, started);
    const left = spotbugsArgumentsFor(plan.reportDir, ON_ENGINE);

    expect(
      finishedSpotbugsRun(plan, { ...environment, NITPICKER_ENGINE: 'off' }, { run }),
    ).toStrictEqual(left);
    expect(sarifResults(plan)).toStrictEqual([]);
    expect(noticeIn(plan)).toEqual(skipped(NO_ENGINE_REASON));
    expect(
      finishedSpotbugsRun({ ...plan, javaHome: plan.reportDir }, environment, { run }),
    ).toStrictEqual(left);
    expect(noticeIn(plan)).toEqual(skipped(noJdkReason(plan.reportDir)));
    expect(finishedSpotbugsRun({ ...plan, sources: [] }, environment, { run })).toStrictEqual([]);
    expect(noticeIn(plan)).toEqual({
      ...skipped('the module has no Java source'),
      ranInstead: true,
    });
    expect(started).toStrictEqual([]);
  });

  it('runs the engine itself when no runner is given and writes a failure notice when it breaks', () => {
    const plan = planIn();
    const messages: string[] = [];

    const added = finishedSpotbugsRun(plan, environment, {
      log: { write: (text) => messages.push(text) },
    });

    expect(added).toStrictEqual(spotbugsArgumentsFor(plan.reportDir, ON_ENGINE));
    expect(noticeIn(plan)).toEqual({
      ...SPOTBUGS_NOTICE,
      reason: `the engine failed: ${process.execPath}: bad option: --files`,
      failed: true,
    });
    expect(messages).toHaveLength(1);
  });

  it('tells the engine the release the module is compiled for, as javac concatenates strings by release', () => {
    const plan = planIn();
    const started: Started[] = [];
    const run = engineWriting({ findings: [] }, started);

    finishedSpotbugsRun({ ...plan, release: '8', source: '11' }, environment, { run });
    finishedSpotbugsRun({ ...plan, source: '1.8' }, environment, { run });
    finishedSpotbugsRun({ ...plan, release: UNRESOLVED_RELEASE }, environment, { run });
    finishedSpotbugsRun(plan, environment, { run });

    const levels = started.map(({ argumentList }) =>
      argumentList.filter((argument) => /^(--release|--source|8|1\.8)$/u.test(argument)),
    );
    expect(levels).toStrictEqual([['--release', '8'], ['--source', '1.8'], [], []]);
  });

  it('reads the release and source level from the plan the build writes', () => {
    expect(
      spotbugsPlanOf({ reportDir: '/r', sources: [], release: '17', source: '11', javaHome: '/j' }),
    ).toStrictEqual({
      reportDir: '/r',
      sources: [],
      classpath: [],
      classes: [],
      processorPath: [],
      projectArguments: [],
      processorOutputs: [],
      generatedRoots: [],
      analyzeGenerated: false,
      runsProcessors: false,
      release: '17',
      source: '11',
      javaHome: '/j',
    });
    expect(spotbugsPlanOf({ reportDir: '/r', javaHome: '/j' })).toStrictEqual({
      reportDir: '/r',
      sources: [],
      classpath: [],
      classes: [],
      processorPath: [],
      projectArguments: [],
      processorOutputs: [],
      generatedRoots: [],
      analyzeGenerated: false,
      runsProcessors: false,
      javaHome: '/j',
    });
  });

  it('tells the engine that Lombok ran, so it knows the members Lombok writes', () => {
    const plan = planIn();
    const started: Started[] = [];
    const run = engineWriting({ findings: [finding('CT_CONSTRUCTOR_THROW', THROWN)] }, started);

    const added = finishedSpotbugsRun(lombokPlanIn('1.18.38'), environment, { run });
    const plain = finishedSpotbugsRun(plan, environment, { run });

    expect(added[0]).toBe('-omitVisitors');
    expect(added[1]?.split(',').includes('ConstructorThrow')).toBe(true);
    expect(added[1]?.split(',').includes('MutableEnum')).toBe(false);
    expect(plain[1]).toBe(
      `MultipleInstantiationsOfSingletons,CloneIdiom,ConstructorThrow,FindHiddenMethod,FindNakedNotify,SharedVariableAtomicityDetector,AtomicityProblem,FindUnsyncGet,FindSleepWithLockHeld,FindTwoLockWait,FindMismatchedWaitOrNotify,SynchronizeAndNullCheckField,ResourceInMultipleThreadsDetector,ReadReturnShouldBeChecked,FindUninitializedGet,RedundantConditions,ConfusionBetweenInheritedAndOuterMethod,IteratorIdioms,DefaultEncodingDetector,FindUselessControlFlow,URLProblems,DumbMethodInvocations,DumbMethods,IDivResultCastToDouble,FindUnconditionalWait,RepeatedConditionals,WaitInLoop,StartInConstructor,MutableEnum,FindDoubleCheck,FindFloatEquality,FindNonShortCircuit,StaticCalendarDetector,FindFieldSelfAssignment,FindOverridableMethodCall,FindSelfComparison,FindSelfComparison2,ThrowingExceptions,PreferZeroLengthArrays,RedundantInterfaces,DateFormatStringChecker,ComparatorIdiom,FindComparatorProblems,EqualsOperandShouldHaveClassCompatibleWithThis,FindRefComparison,FindHEmismatch,FindUnrelatedTypesInGenericContainer,OverridingEqualsNotSymmetrical,DontCatchNullPointerException,WrongMapIterator,BooleanReturnNull,AppendingToAnObjectOutputStream,BadResultSetAccess,SynchronizeOnClassLiteralNotGetClass,VarArgsProblems,OptionalReturnNull,FindBadEndOfStreamCheck,FindBadForLoop,QuestionableBooleanAssignment,DontIgnoreResultOfPutIfAbsent,FormatStringChecker,StringConcatenation,FindDeadLocalStores,FindLocalSelfAssignment2,FindUselessObjects,FindBadCast2,FindUnreleasedLock,FindOpenStream,FindUnsatisfiedObligation,FindJSR166LockMonitorenter,VolatileUsage,SwitchFallthrough,MutableStaticFields,FindReturnRef,LdapInjectionDetector,XssServletDetector,XssJspDetector,JspIncludeDetector,HttpResponseSplittingDetector,ObjectDeserializationDetector,ReDosDetector,SamlIgnoreCommentsDetector,CipherWithNoIntegrityDetector,CustomMessageDigestDetector,DesUsageDetector,HashUnsafeEqualsDetector,InsufficientKeySizeBlowfishDetector,InsufficientKeySizeRsaDetector,NullCipherDetector,RsaNoPaddingDetector,StaticIvDetector,WeakMessageDigestDetector,HazelcastSymmetricEncryptionDetector,BadHexadecimalConversionDetector,PredictableRandomDetector,XxeDetector,SchemaFactoryDetector,TransformerFactoryDetector,ValidatorDetector,XmlStreamReaderDetector,XmlDecoderDetector,WeakTLSDetector,WeakTrustManagerDetector,UnencryptedSocketDetector,UnencryptedServerSocketDetector,CookieFlagsDetector,PersistentCookieDetector,CommandInjectionDetector,PathTraversalDetector,SqlInjectionDetector,SSRFDetector,ScriptInjectionDetector,FileDisclosureDetector,LdapEntryPoisoningDetector,CrlfLogInjectionDetector,XPathInjectionDetector,ExternalConfigurationControlDetector,SmtpHeaderInjectionDetector,HttpParameterPollutionDetector,BeanInjectionDetector,FormatStringManipulationDetector,TrustBoundaryViolationAttributeDetector,TrustBoundaryViolationValueDetector,ConstantPasswordDetector,IntuitiveHardcodePasswordDetector,HardcodePasswordInMapDetector,HardcodedPasswordEqualsDetector,JschPasswordDetector,RuntimeExceptionCapture,EsapiEncryptorDetector,InsecureSmtpSslDetector,PermissiveCORSDetector,CorsRegistryCORSDetector,XmlInjectionDetector,ImproperHandlingUnicodeDetector,ErrorMessageExposureDetector,AnonymousLdapDetector,UnsafeJacksonDeserializationDetector,WeakFilenameUtilsMethodDetector,FileUploadFilenameDetector,DeserializationGadgetDetector,ModificationAfterValidationDetector,VelocityDetector,FreemarkerDetector,SpringUnvalidatedRedirectDetector,SpringEntityLeakDetector,OverlyPermissiveFilePermissionDetector,SuspiciousCommandDetector,RedosAnnotationDetector,SpelViewDetector,SslDisablerDetector,XssMvcApiDetector,GoogleApiKeyDetector,KotlinHardcodedPasswordEqualsDetector,KotlinHardcodePasswordInMapDetector,TDesUsageDetector,FindArgumentAssertions,FindAssertionsWithSideEffects,ConfusedInheritance,InheritanceUnsafeGetResource,NumberConstructor,LazyInit,FindInstanceLockOnSharedStaticData,Naming,InitializationChain,FindMaskedFields,DroppedException,UnvalidatedRedirectDetector,UrlRewritingDetector,FindPublicAttributes,LoadOfKnownNullValue,NoteUnconditionalParamDerefs,CheckRelaxingNullnessAnnotation,${ALWAYS_OMITTED}`,
    );
    expect(started.map(({ argumentList }) => argumentList.includes('--lombok'))).toStrictEqual([
      true,
      false,
    ]);
    expect(runSetting(started[0]?.argumentList, 'spotbugs-only')).toBe(ON_ENGINE.join(','));
    expect(started[1]?.argumentList.includes('--classes')).toBe(false);
  });

  it('gives a Lombok module the patterns the class files javac wrote settle', () => {
    const plan = planIn();
    const lombokPlan = lombokPlanIn('1.18.38');
    const classes = lombokPlan.classes ?? [];
    const started: Started[] = [];
    const run = engineWriting({ findings: [] }, started);

    const leftOut = (reportDir: string): number =>
      Number(readFileSync(path.join(reportDir, 'spotbugs-engine-left-out.txt'), 'utf8'));
    const added = finishedSpotbugsRun(lombokPlan, environment, { run });
    expect(leftOut(lombokPlan.reportDir)).toBeGreaterThan(0);
    const plain = finishedSpotbugsRun({ ...plan, classes }, environment, { run });
    expect(leftOut(plan.reportDir)).toBe(0);

    const omitted = (argumentList: readonly string[]): string[] =>
      (argumentList[argumentList.indexOf('-omitVisitors') + 1] ?? '').split(',');
    const left = omitted(plain).filter((detector) => !omitted(added).includes(detector));
    expect(left).toStrictEqual([
      'SharedVariableAtomicityDetector',
      'AtomicityProblem',
      'FindSleepWithLockHeld',
      'FindTwoLockWait',
      'FindMismatchedWaitOrNotify',
      'ResourceInMultipleThreadsDetector',
      'FindUninitializedGet',
      'RedundantConditions',
      'MutableEnum',
      'FindUselessObjects',
      'Naming',
      'LoadOfKnownNullValue',
      'NoteUnconditionalParamDerefs',
      'CheckRelaxingNullnessAnnotation',
    ]);
    const listed = started[0]?.argumentList ?? [];
    const file = listed[listed.indexOf('--classes') + 1] ?? '';
    expect(readFileSync(file, 'utf8')).toBe(classes.join('\n'));
    expect(started[1]?.argumentList.includes('--classes')).toBe(false);
  });

  const KEPT = 'nitpicker: the engine does not run its SpotBugs patterns, SpotBugs runs them: ';
  const OUTSIDE = ' outside the versions compared with Error Prone (1.18.30 to 1.18.48)\n';
  const ON_PROCESSORS = 'it runs annotation processors and the';

  it.each([
    ['1.18.28', {}, `it runs Lombok 1.18.28,${OUTSIDE}`],
    ['1.18.32', {}, 'it runs Lombok under a lombok.config that does not mark what Lombok writes\n'],
    ['1.18.50', {}, `it runs Lombok 1.18.50,${OUTSIDE}`],
    [undefined, {}, 'it runs annotation processors that may rewrite classes\n'],
    [
      '1.18.38',
      { projectArguments: ['-proc:only'] },
      `${ON_PROCESSORS} project compiles with -proc:only\n`,
    ],
    [
      '1.18.38',
      { classes: [] },
      `${ON_PROCESSORS} build names no class folders to compare its classes with\n`,
    ],
    [
      '1.18.38',
      { processorOutputs: [] },
      `${ON_PROCESSORS} folder they write sources to is missing\n`,
    ],
    [
      '1.18.38',
      { processors: 'other' },
      'it runs Lombok next to an annotation processor that may rewrite classes\n',
    ],
  ])('leaves SpotBugs a Lombok %s module whose conditions fail: %j', (version, extra, reason) => {
    const started: Started[] = [];
    const messages: string[] = [];

    const left = finishedSpotbugsRun(lombokPlanIn(version, extra), environment, {
      run: engineWriting({ findings: [] }, started),
      log: { write: (text) => messages.push(text) },
    });

    expect(left).toStrictEqual([]);
    expect(started).toHaveLength(0);
    expect(messages).toStrictEqual([`${KEPT}${reason}`]);
  });

  it('keeps the engine for a module whose processors are not Lombok and has it audit the class files', () => {
    const started: Started[] = [];
    const plan = processorPlanIn();

    const left = finishedSpotbugsRun(plan, environment, {
      run: engineWriting({ findings: [] }, started),
    });

    expect(left).toHaveLength(4);
    expect(started).toHaveLength(1);
    expect(flagValue(started[0]?.argumentList, '--spotbugs-audit-classes')).toBe(
      plan.classes?.join(path.delimiter),
    );
    expect(flagValue(started[0]?.argumentList, '--spotbugs-context-roots')).toBe('');
    expect(started[0]?.argumentList.includes('--lombok')).toBe(false);
  });

  it('hands every pattern back to SpotBugs when a class file shows a processor rewrote its source', () => {
    const messages: string[] = [];
    const plan = processorPlanIn();
    const rewritten = finding('_Rewritten', 'p.A: field log');

    const start = startSpotbugsOnEngine(plan, environment, {
      run: engineWriting({ findings: [rewritten] }, []),
      log: { write: (text) => messages.push(text) },
    });

    expect(start?.finish()).toBe(false);
    expect(start?.handBack).toStrictEqual(spotbugsDroppedArguments(plan.reportDir));
    expect(existsSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(false);
    expect(noticeIn(plan)).toEqual({
      ...SPOTBUGS_NOTICE,
      reason: 'the engine a class file does not match its source (p.A: field log)',
      failed: false,
      ranInstead: true,
    });
    expect(messages).toStrictEqual([
      'nitpicker: the engine handed its SpotBugs patterns back, SpotBugs runs them: ' +
        'the engine a class file does not match its source (p.A: field log)\n',
    ]);
  });

  it('hands every pattern but the deliberate drops back to SpotBugs when a source does not parse', () => {
    const plan = planIn();

    const added = finishedSpotbugsRun(plan, environment, {
      run: engineWriting({ findings: [], unparsed: ['/src/p/A.java'] }),
    });

    expect(added).toStrictEqual(spotbugsDroppedArguments(plan.reportDir));
    expect(existsSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(false);
    expect(noticeIn(plan)).toEqual({
      ...SPOTBUGS_NOTICE,
      reason: 'the engine it could not read /src/p/A.java',
      failed: false,
      ranInstead: true,
    });
  });

  it('takes the Lombok version the build names when the processor path has no manifest', () => {
    const started: Started[] = [];

    finishedSpotbugsRun(lombokPlanIn(undefined, { lombokVersion: '1.18.38' }), environment, {
      run: engineWriting({ findings: [] }, started),
    });

    expect(started).toHaveLength(1);
  });

  it('skips a detector whose patterns all run on the engine and filters out the others', () => {
    const plan = planIn();
    const exposed = ['EI_EXPOSE_REP', 'MS_EXPOSE_REP'];
    const exclude = path.join(plan.reportDir, EXCLUDE_FILE);

    expect(
      spotbugsArgumentsFor(plan.reportDir, ['CT_CONSTRUCTOR_THROW', ...exposed]),
    ).toStrictEqual(['-omitVisitors', `ConstructorThrow,${ALWAYS_OMITTED}`, '-exclude', exclude]);
    expect(readFileSync(exclude, 'utf8')).toBe(
      [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<FindBugsFilter>',
        '  <Match>',
        `    <Bug pattern="EI_EXPOSE_REP,MS_EXPOSE_REP,${DROPPED_PATTERNS.join(',')}"/>`,
        '  </Match>',
        '</FindBugsFilter>',
        '',
      ].join('\n'),
    );
  });

  it('reads the plan the build writes', () => {
    expect(
      spotbugsPlanOf({
        reportDir: '/r',
        sources: ['/s/A.java'],
        classpath: ['/c'],
        classes: ['/k'],
        processorPath: [],
        javaHome: '/jdk',
      }),
    ).toStrictEqual({
      reportDir: '/r',
      sources: ['/s/A.java'],
      classpath: ['/c'],
      classes: ['/k'],
      processorPath: [],
      projectArguments: [],
      processorOutputs: [],
      generatedRoots: [],
      analyzeGenerated: false,
      runsProcessors: false,
      javaHome: '/jdk',
    });
  });
});

describe('startSpotbugsOnEngine', () => {
  it('hands SpotBugs the arguments the sequential run would, omitted detectors included', () => {
    const plan = planIn();
    const started: Started[] = [];

    const engine = startSpotbugsOnEngine(plan, environment, {
      run: engineWriting({ findings: [finding('EI_EXPOSE_REP', RETURNED)] }, started),
    });

    expect(engine?.arguments).toStrictEqual(spotbugsArgumentsFor(plan.reportDir, ON_ENGINE));
    expect(engine?.arguments[0]).toBe('-omitVisitors');
    const exclude = readFileSync(path.join(plan.reportDir, EXCLUDE_FILE), 'utf8');
    const listed = /pattern="([^"]*)"/.exec(exclude)?.[1]?.split(',') ?? [];
    expect(listed.includes('NP_ALWAYS_NULL')).toBe(true);
    expect(listed.includes('SQL_INJECTION_JDBC')).toBe(false);
    expect(listed.includes('CT_CONSTRUCTOR_THROW')).toBe(false);
    expect(engine?.finish()).toBe(true);
    expect(sarifResults(plan).map((result) => fieldOf(result, 'ruleId'))).toStrictEqual([
      'EI_EXPOSE_REP',
    ]);
  });

  it('says SpotBugs has nothing left to run only when the engine covers every enabled detector', () => {
    const run = engineWriting({ findings: [] }, []);

    const beside = startSpotbugsOnEngine(planIn(), environment, { run });
    const alone = startSpotbugsOnEngine(
      planIn(),
      { ...environment, NITPICKER_SPOTBUGS_DETECTORS: 'ConstructorThrow' },
      { run },
    );

    expect(beside?.alone).toBe(false);
    expect(alone?.alone).toBe(true);
  });

  it('starts nothing when the engine cannot run these sources', () => {
    expect(startSpotbugsOnEngine({ ...planIn(), sources: [] }, environment)).toBeUndefined();
  });
});
