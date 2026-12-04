import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { engineFolders, engineWriting, type Started } from '../test-support/engine-writing.mts';
import {
  ON_ENGINE,
  SPOTBUGS_ENGINE_SARIF,
  spotbugsOnEngine,
  spotbugsPlanOf,
  startSpotbugsOnEngine,
  type SpotbugsEnginePlan,
} from './spotbugs-engine.mts';
import { EXCLUDE_FILE, spotbugsArgumentsFor } from './detectors/spotbugs-detectors.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-engine-');

const OMITTED_WITHOUT_ENGINE_PATTERNS = [
  'MultipleInstantiationsOfSingletons,CloneIdiom,ConstructorThrow,FindHiddenMethod,',
  'FindNakedNotify,FindUnsyncGet,SynchronizeAndNullCheckField,ReadReturnShouldBeChecked,',
  'ConfusionBetweenInheritedAndOuterMethod,IteratorIdioms,DefaultEncodingDetector,',
  'FindUselessControlFlow,URLProblems,DumbMethodInvocations,DumbMethods,IDivResultCastToDouble,',
  'WaitInLoop,StartInConstructor,FindDoubleCheck,FindFloatEquality,FindNonShortCircuit,',
  'StaticCalendarDetector,FindFieldSelfAssignment,FindOverridableMethodCall,FindSelfComparison,',
  'FindSelfComparison2,ComparatorIdiom,FindComparatorProblems,',
  'EqualsOperandShouldHaveClassCompatibleWithThis,DontCatchNullPointerException,',
  'WrongMapIterator,BooleanReturnNull,OptionalReturnNull,FindBadEndOfStreamCheck,',
  'DontIgnoreResultOfPutIfAbsent,StringConcatenation,FindDeadLocalStores,',
  'FindLocalSelfAssignment2,FindBadCast2,FindUnreleasedLock,FindOpenStream,',
  'FindJSR166LockMonitorenter,VolatileUsage,SwitchFallthrough,MutableStaticFields,',
  'FindReturnRef,LdapInjectionDetector',
].join('');
const environment = { NITPICKER_ENGINE: process.execPath };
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
    javaHome,
  };
}

function finding(rule: string, message: string): Record<string, unknown> {
  return { file: '/src/p/A.java', rule, line: 4, column: 1, message };
}

function sarifResults(plan: SpotbugsEnginePlan): readonly unknown[] {
  const sarif = parseJson(readFileSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF), 'utf8'));
  return listOf(fieldOf(listOf(fieldOf(sarif, 'runs'))[0], 'results'));
}

describe('spotbugsOnEngine', () => {
  it('runs the rebuilt patterns and leaves SpotBugs the rest', () => {
    const plan = planIn();
    const started: Started[] = [];

    const added = spotbugsOnEngine(plan, environment, {
      run: engineWriting(
        { findings: [finding('EI_EXPOSE_REP', RETURNED), finding('CT_CONSTRUCTOR_THROW', THROWN)] },
        started,
      ),
    });

    expect(added.slice(0, 3)).toStrictEqual([
      '-omitVisitors',
      'MultipleInstantiationsOfSingletons,CloneIdiom,ConstructorThrow,FindHiddenMethod,FindNakedNotify,SharedVariableAtomicityDetector,AtomicityProblem,FindUnsyncGet,FindSleepWithLockHeld,FindTwoLockWait,FindMismatchedWaitOrNotify,SynchronizeAndNullCheckField,ResourceInMultipleThreadsDetector,ReadReturnShouldBeChecked,FindUninitializedGet,RedundantConditions,ConfusionBetweenInheritedAndOuterMethod,IteratorIdioms,DefaultEncodingDetector,FindUselessControlFlow,URLProblems,DumbMethodInvocations,DumbMethods,IDivResultCastToDouble,WaitInLoop,StartInConstructor,MutableEnum,FindDoubleCheck,FindFloatEquality,FindNonShortCircuit,StaticCalendarDetector,FindFieldSelfAssignment,FindOverridableMethodCall,FindSelfComparison,FindSelfComparison2,ComparatorIdiom,FindComparatorProblems,EqualsOperandShouldHaveClassCompatibleWithThis,DontCatchNullPointerException,WrongMapIterator,BooleanReturnNull,OptionalReturnNull,FindBadEndOfStreamCheck,DontIgnoreResultOfPutIfAbsent,StringConcatenation,FindDeadLocalStores,FindLocalSelfAssignment2,FindUselessObjects,FindBadCast2,FindUnreleasedLock,FindOpenStream,FindJSR166LockMonitorenter,VolatileUsage,SwitchFallthrough,MutableStaticFields,FindReturnRef,LdapInjectionDetector,LoadOfKnownNullValue,NoteUnconditionalParamDerefs',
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
    expect(fieldOf(start?.environment, 'NP_SB_ONLY')).toBe(ON_ENGINE.join(','));
    expect(fieldOf(start?.environment, 'NITPICKER_JDK')).toBe(plan.javaHome);
    expect(readFileSync(path.join(plan.reportDir, 'spotbugs-engine-sources.txt'), 'utf8')).toBe(
      `${plan.sources[0] ?? ''}\n`,
    );
  });

  it.each([
    ['the engine fails', () => ({ status: 3, stdout: '', stderr: 'broken' })],
    [
      'a source does not parse',
      engineWriting({ findings: [], syntaxErrorFiles: ['/src/p/A.java'] }),
    ],
    [
      'a finding cannot be read',
      engineWriting({ findings: [finding('CT_CONSTRUCTOR_THROW', 'odd')] }),
    ],
  ])('leaves every pattern to SpotBugs when %s', (_, run) => {
    const plan = planIn();
    const lines: string[] = [];

    const added = spotbugsOnEngine(plan, environment, {
      run,
      log: { write: (text: string) => lines.push(text) },
    });

    expect(added).toStrictEqual([]);
    expect(existsSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(false);
    expect(lines.join('')).toMatch(
      /^nitpicker: the engine did not run its SpotBugs patterns, SpotBugs runs them: .+\n$/u,
    );
  });

  it('does not start the engine when it is off, the JDK has no jmods or processors run', () => {
    const plan = planIn();
    const processors = path.join(plan.reportDir, 'processors');
    mkdirSync(path.join(processors, 'META-INF/services'), { recursive: true });
    writeFileSync(
      path.join(processors, 'META-INF/services/javax.annotation.processing.Processor'),
      'org.example.Processor\n',
    );
    writeFileSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF), '{}');
    const started: Started[] = [];
    const run = engineWriting({ findings: [] }, started);

    expect(spotbugsOnEngine(plan, { NITPICKER_ENGINE: 'off' }, { run })).toStrictEqual([]);
    expect(existsSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(false);
    expect(
      spotbugsOnEngine({ ...plan, javaHome: plan.reportDir }, environment, { run }),
    ).toStrictEqual([]);
    expect(
      spotbugsOnEngine({ ...plan, processorPath: [processors] }, environment, { run }),
    ).toStrictEqual([]);
    expect(spotbugsOnEngine({ ...plan, sources: [] }, environment, { run })).toStrictEqual([]);
    expect(started).toStrictEqual([]);
  });

  it('runs the engine itself when no runner is given and leaves SpotBugs every pattern on failure', () => {
    const plan = planIn();
    const messages: string[] = [];

    const added = spotbugsOnEngine(plan, environment, {
      log: { write: (text) => messages.push(text) },
    });

    expect(added).toStrictEqual([]);
    expect(messages).toHaveLength(1);
  });

  it('tells the engine the release the module is compiled for, as javac concatenates strings by release', () => {
    const plan = planIn();
    const started: Started[] = [];
    const run = engineWriting({ findings: [] }, started);

    spotbugsOnEngine({ ...plan, release: '8', source: '11' }, environment, { run });
    spotbugsOnEngine({ ...plan, source: '1.8' }, environment, { run });
    spotbugsOnEngine({ ...plan, release: UNRESOLVED_RELEASE }, environment, { run });
    spotbugsOnEngine(plan, environment, { run });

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
      javaHome: '/j',
    });
  });

  it('tells the engine that Lombok ran, so it knows the members Lombok writes', () => {
    const plan = planIn();
    const lombok = path.join(plan.reportDir, 'lombok');
    mkdirSync(path.join(lombok, 'META-INF/services'), { recursive: true });
    writeFileSync(
      path.join(lombok, 'META-INF/services/javax.annotation.processing.Processor'),
      'lombok.launch.AnnotationProcessorHider$AnnotationProcessor\n',
    );
    writeFileSync(path.join(lombok, 'META-INF/MANIFEST.MF'), 'Lombok-Version: 1.18.36\n');
    const started: Started[] = [];
    const run = engineWriting({ findings: [finding('CT_CONSTRUCTOR_THROW', THROWN)] }, started);

    const added = spotbugsOnEngine({ ...plan, processorPath: [lombok] }, environment, { run });
    const plain = spotbugsOnEngine(plan, environment, { run });

    expect(added.slice(0, 2)).toStrictEqual([
      '-omitVisitors',
      'CloneIdiom,ConstructorThrow,FindNakedNotify,SynchronizeAndNullCheckField,ReadReturnShouldBeChecked,ConfusionBetweenInheritedAndOuterMethod,IteratorIdioms,DefaultEncodingDetector,FindUselessControlFlow,URLProblems,DumbMethodInvocations,DumbMethods,IDivResultCastToDouble,WaitInLoop,StartInConstructor,FindDoubleCheck,FindFloatEquality,FindNonShortCircuit,StaticCalendarDetector,FindFieldSelfAssignment,FindOverridableMethodCall,FindSelfComparison,FindSelfComparison2,ComparatorIdiom,FindComparatorProblems,EqualsOperandShouldHaveClassCompatibleWithThis,DontCatchNullPointerException,WrongMapIterator,BooleanReturnNull,OptionalReturnNull,FindBadEndOfStreamCheck,DontIgnoreResultOfPutIfAbsent,StringConcatenation,FindLocalSelfAssignment2,FindBadCast2,FindUnreleasedLock,FindOpenStream,FindJSR166LockMonitorenter,VolatileUsage,SwitchFallthrough,FindReturnRef,LdapInjectionDetector',
    ]);
    expect(plain[1]).toBe(
      'MultipleInstantiationsOfSingletons,CloneIdiom,ConstructorThrow,FindHiddenMethod,FindNakedNotify,SharedVariableAtomicityDetector,AtomicityProblem,FindUnsyncGet,FindSleepWithLockHeld,FindTwoLockWait,FindMismatchedWaitOrNotify,SynchronizeAndNullCheckField,ResourceInMultipleThreadsDetector,ReadReturnShouldBeChecked,FindUninitializedGet,RedundantConditions,ConfusionBetweenInheritedAndOuterMethod,IteratorIdioms,DefaultEncodingDetector,FindUselessControlFlow,URLProblems,DumbMethodInvocations,DumbMethods,IDivResultCastToDouble,WaitInLoop,StartInConstructor,MutableEnum,FindDoubleCheck,FindFloatEquality,FindNonShortCircuit,StaticCalendarDetector,FindFieldSelfAssignment,FindOverridableMethodCall,FindSelfComparison,FindSelfComparison2,ComparatorIdiom,FindComparatorProblems,EqualsOperandShouldHaveClassCompatibleWithThis,DontCatchNullPointerException,WrongMapIterator,BooleanReturnNull,OptionalReturnNull,FindBadEndOfStreamCheck,DontIgnoreResultOfPutIfAbsent,StringConcatenation,FindDeadLocalStores,FindLocalSelfAssignment2,FindUselessObjects,FindBadCast2,FindUnreleasedLock,FindOpenStream,FindJSR166LockMonitorenter,VolatileUsage,SwitchFallthrough,MutableStaticFields,FindReturnRef,LdapInjectionDetector,LoadOfKnownNullValue,NoteUnconditionalParamDerefs',
    );
    expect(started.map(({ argumentList }) => argumentList.includes('--lombok'))).toStrictEqual([
      true,
      false,
    ]);
    expect(fieldOf(started[0]?.environment, 'NP_SB_ONLY')).toBe(ON_ENGINE.join(','));
    expect(started[0]?.argumentList.includes('--classes')).toBe(false);
  });

  it('gives a Lombok module the patterns the class files javac wrote settle', () => {
    const plan = planIn();
    const lombok = path.join(plan.reportDir, 'lombok');
    mkdirSync(path.join(lombok, 'META-INF/services'), { recursive: true });
    writeFileSync(
      path.join(lombok, 'META-INF/services/javax.annotation.processing.Processor'),
      'lombok.launch.AnnotationProcessorHider$AnnotationProcessor\n',
    );
    writeFileSync(path.join(lombok, 'META-INF/MANIFEST.MF'), 'Lombok-Version: 1.18.36\n');
    const started: Started[] = [];
    const run = engineWriting({ findings: [] }, started);
    const classes = ['/build/classes/java/main'];

    const added = spotbugsOnEngine({ ...plan, processorPath: [lombok], classes }, environment, {
      run,
    });
    const plain = spotbugsOnEngine({ ...plan, classes }, environment, { run });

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
      'LoadOfKnownNullValue',
      'NoteUnconditionalParamDerefs',
    ]);
    const listed = started[0]?.argumentList ?? [];
    const file = listed[listed.indexOf('--classes') + 1] ?? '';
    expect(readFileSync(file, 'utf8')).toBe(classes.join('\n'));
    expect(started[1]?.argumentList.includes('--classes')).toBe(false);
  });

  it('leaves SpotBugs a Lombok module whose Lombok does not mark what it writes', () => {
    const plan = planIn();
    const lombok = path.join(plan.reportDir, 'lombok');
    mkdirSync(path.join(lombok, 'META-INF/services'), { recursive: true });
    writeFileSync(
      path.join(lombok, 'META-INF/services/javax.annotation.processing.Processor'),
      'lombok.launch.AnnotationProcessorHider$AnnotationProcessor\n',
    );
    const started: Started[] = [];
    const run = engineWriting({ findings: [] }, started);
    const classes = ['/build/classes/java/main'];
    const lombokPlan = { ...plan, processorPath: [lombok], classes };

    expect(spotbugsOnEngine(lombokPlan, environment, { run })).toStrictEqual([]);
    writeFileSync(path.join(lombok, 'META-INF/MANIFEST.MF'), 'Lombok-Version: 1.18.32\n');
    expect(spotbugsOnEngine(lombokPlan, environment, { run })).toStrictEqual([]);
    expect(
      spotbugsOnEngine({ ...lombokPlan, lombokVersion: '1.18.34' }, environment, { run }),
    ).toStrictEqual([
      '-omitVisitors',
      OMITTED_WITHOUT_ENGINE_PATTERNS,
      '-exclude',
      path.join(plan.reportDir, EXCLUDE_FILE),
    ]);
    expect(started).toHaveLength(1);
  });

  it('leaves out the FindSecBugs LDAP injection detector once the engine reports its only pattern', () => {
    const plan = planIn();

    expect(spotbugsArgumentsFor(plan.reportDir, ['LDAP_INJECTION'])).toStrictEqual([
      '-omitVisitors',
      'LdapInjectionDetector',
    ]);
  });

  it('skips a detector whose patterns all run on the engine and filters out the others', () => {
    const plan = planIn();
    const exposed = ['EI_EXPOSE_REP', 'MS_EXPOSE_REP'];
    const exclude = path.join(plan.reportDir, EXCLUDE_FILE);

    expect(
      spotbugsArgumentsFor(plan.reportDir, ['CT_CONSTRUCTOR_THROW', ...exposed]),
    ).toStrictEqual(['-omitVisitors', 'ConstructorThrow', '-exclude', exclude]);
    expect(readFileSync(exclude, 'utf8')).toBe(
      [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<FindBugsFilter>',
        '  <Match>',
        '    <Bug pattern="EI_EXPOSE_REP,MS_EXPOSE_REP"/>',
        '  </Match>',
        '</FindBugsFilter>',
        '',
      ].join('\n'),
    );
    expect(spotbugsArgumentsFor(plan.reportDir, [])).toStrictEqual([]);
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
      javaHome: '/jdk',
    });
  });
});

describe('startSpotbugsOnEngine', () => {
  it('hands SpotBugs a filter for every engine pattern and no omitted detectors', () => {
    const plan = planIn();
    const started: Started[] = [];

    const engine = startSpotbugsOnEngine(plan, environment, {
      run: engineWriting({ findings: [finding('EI_EXPOSE_REP', RETURNED)] }, started),
    });

    expect(engine?.arguments).toStrictEqual(['-exclude', path.join(plan.reportDir, EXCLUDE_FILE)]);
    expect(readFileSync(path.join(plan.reportDir, EXCLUDE_FILE), 'utf8')).toBe(
      [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<FindBugsFilter>',
        '  <Match>',
        `    <Bug pattern="${ON_ENGINE.join(',')}"/>`,
        '  </Match>',
        '</FindBugsFilter>',
        '',
      ].join('\n'),
    );
    expect(engine?.finish()).toBe(true);
    expect(sarifResults(plan).map((result) => fieldOf(result, 'ruleId'))).toStrictEqual([
      'EI_EXPOSE_REP',
    ]);
  });

  it('says SpotBugs must run again, with no engine report left, when the engine fails', () => {
    const plan = planIn();
    const messages: string[] = [];

    const engine = startSpotbugsOnEngine(plan, environment, {
      run: () => ({ status: 3, stdout: '', stderr: 'broken' }),
      log: { write: (text) => messages.push(text) },
    });

    expect(engine?.finish()).toBe(false);
    expect(existsSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(false);
    expect(existsSync(path.join(plan.reportDir, EXCLUDE_FILE))).toBe(false);
    expect(messages).toEqual([
      'nitpicker: the engine did not run its SpotBugs patterns, SpotBugs runs them: broken\n',
    ]);
  });

  it('runs the engine in its own process when no runner is given, and says when it fails', () => {
    const plan = planIn();
    const messages: string[] = [];

    const engine = startSpotbugsOnEngine(plan, environment, {
      log: { write: (text) => messages.push(text) },
    });

    expect(engine?.finish()).toBe(false);
    expect(existsSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(false);
    expect(messages).toHaveLength(1);
  });

  it('starts nothing when the engine cannot run these sources', () => {
    const plan = planIn();

    expect(startSpotbugsOnEngine({ ...plan, sources: [] }, environment)).toBeUndefined();
  });
});
