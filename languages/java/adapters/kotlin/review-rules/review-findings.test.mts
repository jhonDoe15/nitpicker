import {
  KOTLIN_REVIEW_EXCEPTION_RULES,
  KOTLIN_EXCEPTION_RULES,
} from '../../../catalog/kotlin/rules/kotlin-rule-list.mts';
import {
  BLOCKING_RULE,
  DISABLED_RULE,
  REVIEW_TOOL,
  SOURCE_TOOL,
  SWALLOWED_CANCELLATION_RULE,
  SWALLOWED_INTERRUPT_RULE,
} from '../../../catalog/kotlin/rules/review-rule-names.mts';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { parseAnalyzerReport } from '../../../../../core/diff/comparison/finding-schema.mts';
import { validateKotlinOptions } from '../../../catalog/kotlin/kotlin-exceptions.mts';
import { buildViews as untypedBuildViews } from './build-view.mts';
import { withoutCoveredFindings as untypedWithoutCovered } from './finding/review-finding.mts';
import { readKotlinFacts } from './report/kotlin-report.mts';
import { readKotlinReviewFindings as untypedReadFindings } from './review-findings.mts';
import {
  SPRING_HTTP_CLIENT_PER_CALL,
  SPRING_RULES,
} from '../../../catalog/kotlin/rules/spring-review-names.mts';
import { testMethod } from './test-support/facts.mts';
import type { Loose } from './test-support/loose-facts.mts';
import {
  call,
  cleanupCall,
  file,
  fn,
  klass,
  parameter,
  testFile,
  useLaunch,
  wait,
} from './test-support/loose-facts.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';

type ReviewContext = {
  reportRoot: string;
  projectRoot: string;
  manifest: Loose;
  modules?: Loose[];
};

function isFinding(value: unknown): value is Finding {
  return typeof fieldOf(value, 'rule') === 'string';
}

function readKotlinReviewFindings(context: ReviewContext): Finding[] {
  const found: unknown = Reflect.apply(untypedReadFindings, undefined, [context]);
  return listOf(found).filter(isFinding);
}

function buildViews(): (input: {
  reportRoot: string;
  projectRoot: string;
  modules: Loose[];
}) => unknown {
  const views = untypedBuildViews();
  return (input) => {
    const view: unknown = Reflect.apply(views, undefined, [input]);
    return view;
  };
}

function withoutCoveredFindings(
  findings: Loose[],
  options?: { exceptions: Loose[]; modulePath: string },
): Finding[] {
  const kept: unknown = Reflect.apply(untypedWithoutCovered, undefined, [findings, options]);
  return listOf(kept).filter(isFinding);
}

const temporaryRoots: string[] = [];

afterEach(() => {
  for (const root of temporaryRoots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function projectWith(facts?: Loose) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-kotlin-review-'));
  temporaryRoots.push(root);
  const reportRoot = path.join(root, 'build/nitpicker');
  mkdirSync(reportRoot, { recursive: true });
  if (facts !== undefined) {
    writeFileSync(
      path.join(reportRoot, 'kotlin-facts.json'),
      JSON.stringify({ design: { modules: [], types: [], callables: [] }, ...facts }),
    );
  }
  return { root, reportRoot };
}

describe('readKotlinReviewFindings', () => {
  it('is empty when the facts report is missing or lists no files', () => {
    const missing = projectWith();
    const empty = projectWith({ files: [] });

    expect(readKotlinFacts(missing.reportRoot)).toEqual({ files: [], skipped: [] });
    expect(
      readKotlinReviewFindings({ ...missing, projectRoot: missing.root, manifest: {} }),
    ).toEqual([]);
    expect(readKotlinReviewFindings({ ...empty, projectRoot: empty.root, manifest: {} })).toEqual(
      [],
    );
  });

  it('reads every rule from one facts report and produces findings the schema accepts', () => {
    const facts = {
      files: [
        file({
          classes: [
            klass('Mailer', {
              visibility: 'internal',
              primaryParameters: [parameter('retries', 'Int', { default: true })],
            }),
          ],
          calls: [call('Mailer')],
          handlers: [
            {
              line: 5,
              symbol: 'Mailer.send',
              type: 'InterruptedException',
              name: 'e',
              cancellation: false,
              interrupt: true,
            },
          ],
        }),
        testFile({
          classes: [klass('SampleTest')],
          functions: [testMethod(), fn('helper')],
          waits: [wait('sleep')],
        }),
      ],
    };
    const { root, reportRoot } = projectWith(facts);

    const findings = readKotlinReviewFindings({ reportRoot, projectRoot: root, manifest: {} });

    expect(findings.map(({ tool, rule }) => `${tool}/${rule}`).sort()).toEqual([
      'pmd/FixedSleepInTest',
      'pmd/SwallowedInterrupt',
      'structure/unused-option',
    ]);
    expect(() => parseAnalyzerReport({ findings }, 'kotlin')).not.toThrow();
  });
});

describe('readKotlinReviewFindings when one rule crashes', () => {
  it('keeps the findings of the other rules and reports the crash as a tool error', () => {
    const facts = {
      files: [
        file({ handlers: [null as never] }),
        testFile({
          classes: [klass('SampleTest')],
          functions: [testMethod(), fn('helper')],
          waits: [wait('sleep')],
        }),
      ],
    };
    const { root, reportRoot } = projectWith(facts);

    const findings = readKotlinReviewFindings({ reportRoot, projectRoot: root, manifest: {} });

    expect(findings.map(({ rule, classification }) => `${rule} ${classification}`).sort()).toEqual([
      'FixedSleepInTest enforceable',
      'internal-error tool-error',
    ]);
    expect(findings.find(({ rule }) => rule === 'internal-error')?.message).toContain(
      'Internal error in the kotlin analyzer, so its swallowed handler checks did not run',
    );
    expect(() => parseAnalyzerReport({ findings }, 'kotlin')).not.toThrow();
  });
});

describe('readKotlinReviewFindings for coroutine lifetimes', () => {
  it('reads the cleanup and use-block facts of a file into kotlin-source findings the schema accepts', () => {
    const facts = {
      files: [
        file({
          imports: [{ path: 'kotlinx.coroutines', all: true }],
          cleanupCalls: [cleanupCall('delay')],
          useLaunches: [useLaunch()],
        }),
      ],
    };
    const { root, reportRoot } = projectWith(facts);

    const findings = readKotlinReviewFindings({ reportRoot, projectRoot: root, manifest: {} });

    expect(findings.map(({ tool, rule }) => `${tool}/${rule}`).sort()).toEqual([
      'kotlin-source/ChildCoroutineOutlivesResource',
      'kotlin-source/SuspendFunInFinallySection',
    ]);
  });
});

describe('readKotlinReviewFindings design facts', () => {
  it('adds a tool error when the facts report lacks the design facts of its files', () => {
    const { root, reportRoot } = projectWith({ files: [file()] });
    writeFileSync(path.join(reportRoot, 'kotlin-facts.json'), JSON.stringify({ files: [file()] }));

    const findings = readKotlinReviewFindings({ reportRoot, projectRoot: root, manifest: {} });

    expect(findings.map(({ rule, classification }) => `${rule} ${classification}`)).toEqual([
      'design-facts tool-error',
    ]);
  });
});

describe('readKotlinReviewFindings on the test sources', () => {
  it.each([
    ['next to the facts', { files: [testFile()] }],
    ['when the facts report lists no files', { files: [] }],
  ])('reads the Kotlin test sources of the manifest %s', (_name, facts) => {
    const { root, reportRoot } = projectWith(facts);
    mkdirSync(path.join(root, 'src/test/kotlin'), { recursive: true });
    writeFileSync(
      path.join(root, 'src/test/kotlin/SkippedTest.kt'),
      'class SkippedTest {\n    @Test\n    @Disabled\n    fun later() { assertEquals(1, 1) }\n}\n',
    );

    const findings = readKotlinReviewFindings({
      reportRoot,
      projectRoot: root,
      manifest: { kotlinTestSourceRoots: ['src/test/kotlin'] },
    });

    expect(
      findings.map(({ tool, rule, path: file, location }) => [tool, rule, file, location?.line]),
    ).toEqual([[REVIEW_TOOL, DISABLED_RULE, 'src/test/kotlin/SkippedTest.kt', 3]]);
    expect(() => parseAnalyzerReport({ findings }, 'kotlin')).not.toThrow();
  });
});

describe('readKotlinReviewFindings across the project', () => {
  function twoModules(own: Loose, sibling: Loose) {
    const first = projectWith(own);
    const second = projectWith(sibling);
    return {
      first,
      modules: [
        { reportRoot: first.reportRoot, path: ':', manifest: { sourceRoots: [] } },
        { reportRoot: second.reportRoot, path: ':billing', manifest: { sourceRoots: [] } },
      ],
    };
  }

  it('reads a test fake of a class declared in a sibling module as a fake of a main class', () => {
    const fake = testFile({
      classes: [klass('SampleTest'), klass('FakeClock', { supers: ['Clock'] })],
      functions: [testMethod()],
      waits: [
        wait('sleep', {
          scopes: [
            { k: 'fun', name: 'now' },
            { k: 'class', name: 'FakeClock', qualified: 'FakeClock', supers: ['Clock'] },
          ],
        }),
      ],
    });
    const { first, modules } = twoModules(
      { files: [fake] },
      { files: [file({ classes: [klass('Clock', { kind: 'interface' })] })] },
    );
    const context = { reportRoot: first.reportRoot, projectRoot: first.root, manifest: {} };

    expect(readKotlinReviewFindings(context)).toHaveLength(1);
    expect(readKotlinReviewFindings({ ...context, modules })).toEqual([]);
  });

  it('judges a public option by its own published flag and the Java sources of every module', () => {
    const format = fn('format', {
      parameters: [parameter('value', 'Int'), parameter('pad', 'Int', { default: true })],
    });
    const { first, modules } = twoModules(
      {
        files: [
          file({ functions: [format], calls: [call('format', { positional: 1 })] }),
          testFile({ calls: [call('format', { positional: 2 })] }),
        ],
      },
      { files: [] },
    );
    const context = { reportRoot: first.reportRoot, projectRoot: first.root, manifest: {} };
    const javaRoot = path.join(first.root, 'billing/src/main/java');
    const judgedWith = (index: number, manifest: Loose) =>
      readKotlinReviewFindings({
        ...context,
        modules: modules.map((module, at) =>
          at === index ? { ...module, manifest: { ...module.manifest, ...manifest } } : module,
        ),
      });

    expect(judgedWith(0, {})).toHaveLength(1);
    expect(judgedWith(0, { published: true })).toEqual([]);
    mkdirSync(javaRoot, { recursive: true });
    writeFileSync(path.join(javaRoot, 'Bill.java'), 'class Bill { int a = Kt.format(1, 2); }\n');
    expect(judgedWith(1, { sourceRoots: ['billing/src/main/java'] })).toEqual([]);
    expect(
      judgedWith(1, {
        kotlinCallerGaps: [{ label: 'the included build tools', reaches: [':'] }],
      }).map(({ symbol, classification }) => `${String(symbol)} ${classification}`),
    ).toEqual(['callers-not-analyzed descriptive']);
  });

  it('reads the facts of the build once for every module of a report', () => {
    const { first, modules } = twoModules({ files: [file()] }, { files: [testFile()] });
    const views = buildViews();
    const view = views({ reportRoot: first.reportRoot, projectRoot: first.root, modules });

    expect(
      views({ reportRoot: modules[1]?.reportRoot ?? '', projectRoot: first.root, modules }),
    ).toBe(view);
    expect(listOf(fieldOf(view, 'files')).map((entry) => fieldOf(entry, 'test'))).toEqual([
      false,
      true,
    ]);
  });

  it('does not stop at a Kotlin name that is not a valid pattern when it scans Java sources', () => {
    const { root, reportRoot } = projectWith({
      files: [
        file({
          functions: [
            fn('weird (name', {
              visibility: 'private',
              parameters: [parameter('a', 'Int'), parameter('b', 'Int', { default: true })],
            }),
          ],
          calls: [call('weird (name', { positional: 1 })],
        }),
      ],
    });
    mkdirSync(path.join(root, 'src/main/java'), { recursive: true });
    writeFileSync(path.join(root, 'src/main/java/A.java'), 'class A {}\n');

    const findings = readKotlinReviewFindings({
      reportRoot,
      projectRoot: root,
      manifest: { sourceRoots: ['src/main/java'] },
    });

    expect(findings).toHaveLength(1);
  });

  it('leaves a file whose collection was skipped out of the facts', () => {
    const { reportRoot } = projectWith({ files: [{ file: 'a.kt', test: false, skipped: true }] });

    expect(readKotlinFacts(reportRoot)).toEqual({
      files: [],
      skipped: [{ file: 'a.kt', test: false }],
    });
  });
});

describe('Kotlin exception rules for the review rules', () => {
  it('lists each rule as it is printed and accepts an exception for it', () => {
    expect(KOTLIN_REVIEW_EXCEPTION_RULES).toEqual([
      'pmd/FixedSleepInTest',
      'pmd/NegativeWaitInTest',
      'pmd/DisabledTest',
      'pmd/FocusedTest',
      'pmd/RetryInTest',
      'pmd/ServerOrContainerPerTest',
      'pmd/AssertionInControlFlow',
      'pmd/CoroutineEscapesTest',
      'pmd/FloatEqualityInTest',
      'pmd/WeakAssertionInTest',
      'pmd/DroppedCallbackInTest',
      'pmd/MessageAfterAssertion',
      'pmd/GlobalStateLeakInTest',
      'pmd/RealClockInTest',
      'pmd/RandomInTest',
      'pmd/NetworkInTest',
      'pmd/SharedTestState',
      'pmd/MockedSubjectInTest',
      'pmd/StaticMockOfProjectType',
      'pmd/RelaxedMockInTest',
      'pmd/SpringUnusedContext',
      'pmd/ExhaustiveEnumPredicate',
      'pmd/StaticForwardingWrapper',
      'pmd/ForwardingMethodAlias',
      'pmd/SingularAndPluralMember',
      'pmd/timeout-abandons-operation',
      'pmd/NonAtomicUpdateAcrossSuspension',
      'pmd/SwallowedInterrupt',
      'pmd/SwallowedCancellation',
      'pmd/LockOrderInversion',
      'pmd/InconsistentFieldLocking',
      'pmd/ServiceLocatorLookup',
      'pmd/ValidationAnnotationTarget',
      'pmd/ClassLoadEffect',
      'pmd/UnboundedThreadPool',
      'pmd/RecursiveMapUpdate',
      'pmd/StreamedRowsCollected',
      'pmd/ReusableObjectPerCall',
      'pmd/GeneratedMemberCycle',
      'pmd/GeneratedEqualsSkipsSuperclass',
      ...SPRING_RULES.map((rule) => `pmd/${rule}`),
      'pmd/SpringQueryConcatenation',
      'unused-option',
      'kotlin-source/SuspendFunInFinallySection',
      'kotlin-source/ChildCoroutineOutlivesResource',
      'kotlin-source/BlockingCallInCoroutine',
      'kotlin-source/TimeoutWithoutSuspension',
    ]);
  });

  it.each(KOTLIN_REVIEW_EXCEPTION_RULES)(
    'accepts an exception for %s and lists it among the Kotlin exception rules',
    (rule) => {
      const config = {
        preset: 'kotlin',
        exceptions: [{ rule, paths: ['src/**'], reason: 'intended' }],
      };
      expect(KOTLIN_EXCEPTION_RULES).toContain(rule);
      expect(() => {
        validateKotlinOptions(config);
      }).not.toThrow();
    },
  );

  const onKotlinSource = (rule: string) => ({
    preset: 'kotlin',
    exceptions: [{ rule, paths: ['src/main/kotlin/demo/A.kt'], reason: 'x' }],
  });

  it.each(['pmd/SpringConstructorInjection', 'pmd/JpaLazyFetching', 'pmd/SpringDataNoSaveInLoop'])(
    'accepts an exception for %s on a Kotlin source, where the Kotlin rule reports it',
    (rule) => {
      expect(() => {
        validateKotlinOptions(onKotlinSource(rule));
      }).not.toThrow();
    },
  );

  it('rejects a pmd id no Kotlin rule prints when its paths name only Kotlin sources', () => {
    expect(() => {
      validateKotlinOptions(onKotlinSource('pmd/SpringFieldInjection'));
    }).toThrow('reported in .java files only: its paths name Kotlin sources');
  });
});

describe('withoutCoveredFindings', () => {
  const at = (tool: string, rule: string, line: number) => ({
    tool,
    rule,
    path: 'A.kt',
    location: { line },
  });

  it('keeps one finding when a Spring rule names the allowed form for the same client', () => {
    const findings = [
      at(SOURCE_TOOL, 'HttpWithoutTimeout', 3),
      at(REVIEW_TOOL, SPRING_HTTP_CLIENT_PER_CALL, 3),
      at(SOURCE_TOOL, 'HttpWithoutTimeout', 9),
    ];

    expect(withoutCoveredFindings(findings)).toEqual([findings[1], findings[2]]);
  });

  it('keeps the blocking-call finding when an unbounded wait is reported on the same line', () => {
    const findings = [
      at(SOURCE_TOOL, 'UnboundedWait', 3),
      at(SOURCE_TOOL, BLOCKING_RULE, 3),
      at(SOURCE_TOOL, 'ReactorBlockWithoutTimeout', 5),
      at(SOURCE_TOOL, BLOCKING_RULE, 5),
      at(SOURCE_TOOL, 'UnboundedWait', 9),
    ];

    expect(withoutCoveredFindings(findings)).toEqual([findings[1], findings[3], findings[4]]);
  });

  it('keeps the Kotlin finding when an exception lifts the Spring finding on that line', () => {
    const findings = [
      at(SOURCE_TOOL, 'HttpWithoutTimeout', 3),
      at(REVIEW_TOOL, SPRING_HTTP_CLIENT_PER_CALL, 3),
    ];
    const exceptions = [{ rule: 'pmd/SpringHttpClientPerCall', glob: 'app/A.kt' }];

    expect(withoutCoveredFindings(findings, { exceptions, modulePath: 'app' })).toEqual(findings);
    expect(withoutCoveredFindings(findings, { exceptions, modulePath: 'other' })).toEqual(
      findings.slice(1),
    );
  });

  it('keeps one finding for a swallowed cancellation or interrupt and for a fixed sleep in a test', () => {
    const findings = [
      at(SOURCE_TOOL, 'CatchOnlyLogsOrReturnsDefault', 4),
      at(REVIEW_TOOL, SWALLOWED_INTERRUPT_RULE, 4),
      at(SOURCE_TOOL, 'CatchOnlyLogsOrReturnsDefault', 8),
      at(REVIEW_TOOL, SWALLOWED_CANCELLATION_RULE, 8),
      at(SOURCE_TOOL, 'CatchOnlyLogsOrReturnsDefault', 12),
      at('detekt', 'detekt.coroutines.SleepInsteadOfDelay', 15),
      at(REVIEW_TOOL, 'FixedSleepInTest', 15),
      at('detekt', 'detekt.coroutines.SleepInsteadOfDelay', 20),
    ];

    expect(withoutCoveredFindings(findings)).toEqual([
      findings[1],
      findings[3],
      findings[4],
      findings[6],
      findings[7],
    ]);
  });
});
