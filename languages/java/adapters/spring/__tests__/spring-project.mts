import { cpSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { runJavaDiff } from '../../java-diff.mts';
import { sourceTextReader } from '../../reporting/function-locator.mts';
import { withoutUnconstrainedBodies } from '../web/request-body-constraints.mts';
import { withCrossedFetches } from '../../jpa/fetches/fetch-filter.mts';
import { schemaChecked } from '../../../../../core/diff/comparison/test-support/findings-schema-check.mts';
import { commitBranch, runGitIn } from '../../test-support/gradle-e2e.mts';
import { readPmdReport } from '../../reporting/sarif/engine/pmd-engine-findings.mts';
import { readSarifReport } from '../../reporting/sarif/sarif-reports.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import type { JavaRunOptions } from '../../typed/java-run-options.mts';
import {
  fieldOf,
  fieldsOf,
  listOf,
  numberOr,
  textOf,
  textsOf,
} from '../../../../../shared/values/readers.mts';

type BodyFinding = JavaFinding & {
  readonly location: { readonly line: number; readonly column: number };
};

const readSourceText: (projectRoot: string) => (file: string) => string | undefined =
  sourceTextReader;
const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const maven = process.env['NITPICKER_MAVEN'];
const fixture = path.join(
  path.resolve(import.meta.dirname, '..'),
  '..',
  'fixtures',
  'spring-project',
);
const reviewFixture = path.join(
  path.resolve(import.meta.dirname, '..'),
  '..',
  'java-e2e',
  'fixtures',
  'review-rules',
);
const SPRING_RULE = /^(?:Spring|Jpa|IoCallInLoop$)/;
const SOURCE_ROOT = 'src/main/java';
const VIOLATION_MARKER = /\/\/ violation: (.*)$/;
const CHECKSTYLE_VERSION = /<checkstyle version="([^"]+)">/;
function javaFiles(root: string): string[] {
  return readdirSync(root, { recursive: true, encoding: 'utf8' })
    .filter((name) => name.endsWith('.java'))
    .map((name) => path.join(root, name));
}
function expectedViolations(sourceRoot: string): string[] {
  return javaFiles(sourceRoot)
    .flatMap((file) =>
      readFileSync(file, 'utf8')
        .split('\n')
        .flatMap((line, index) => {
          const marker = VIOLATION_MARKER.exec(line);
          return marker === null
            ? []
            : String(marker[1])
                .split(',')
                .map(
                  (rule) =>
                    `${path.relative(sourceRoot, file).split(path.sep).join('/')}:${String(index + 1)} ${rule.trim()}`,
                );
        }),
    )
    .sort();
}
function reportedViolations(reportDir: string, projectRoot: string): string[] {
  const [run] = listOf(fieldOf(readPmdReport(reportDir, readSarifReport), 'runs'));
  const findings = listOf(fieldOf(run, 'results'))
    .filter((result) => SPRING_RULE.test(textOf(fieldOf(result, 'ruleId'))))
    .map((result): BodyFinding => {
      const { artifactLocation, region } = fieldsOf(
        fieldOf(listOf(fieldOf(result, 'locations'))[0], 'physicalLocation'),
      );
      const file = path.relative(
        projectRoot,
        new URL(textOf(fieldOf(artifactLocation, 'uri'))).pathname,
      );
      return {
        tool: 'pmd',
        rule: textOf(fieldOf(result, 'ruleId')),
        path: file.split(path.sep).join('/'),
        location: {
          line: numberOr(fieldOf(region, 'startLine'), 0),
          column: numberOr(fieldOf(region, 'startColumn'), 0),
        },
      };
    });
  return withCrossedFetches(
    withoutUnconstrainedBodies(findings, {
      projectRoot,
      roots: [SOURCE_ROOT],
      readText: readSourceText(projectRoot),
    }),
    { projectRoot, sourceRoots: [SOURCE_ROOT] },
  )
    .map(
      ({ rule, path: file, location }) =>
        `${path.posix.relative(SOURCE_ROOT, file)}:${String(location?.line ?? 0)} ${rule}`,
    )
    .sort();
}
const REVIEW_MARKER = /\/\/ violation: ([\w-]+(?:, [\w-]+)*)/u;
const REVIEW_RULES = new Set([
  'FixedSleepInTest',
  'NegativeWaitInTest',
  'IgnoredTimedWaitInTest',
  'FloatEqualityInTest',
  'WeakAssertionInTest',
  'RetryInTest',
  'MockedSubjectInTest',
  'StaticMockOfProjectType',
  'GlobalStateLeakInTest',
  'RealClockInTest',
  'WallClockBoundInTest',
  'RandomInTest',
  'NetworkInTest',
  'FixedPortInTest',
  'SharedTempPathInTest',
  'MovingImageInTest',
  'ServerOrContainerPerTest',
  'SharedTestState',
  'HashOrderAssertedInTest',
  'ExhaustiveEnumPredicate',
  'StaticForwardingWrapper',
  'ForwardingMethodAlias',
  'ForwardDropsParameter',
  'SiblingValuePassed',
  'LoopUpdateAwayFromExit',
  'ConstantIndexBeyondGuard',
  'AffixLengthMismatch',
  'FirstElementOfMaybeEmpty',
  'LockInFinally',
  'ConcatenationComparedWithNull',
  'InvertedEqualsCheck',
  'SubtractionComparison',
  'GetterReturnsSiblingField',
  'OppositeBoundAssigned',
  'ChangeNamedEquality',
  'ReceiverPassedAsArgument',
  'ServiceLocatorLookup',
  'SingularAndPluralMember',
  'HttpWithoutTimeout',
  'WeakHmac',
  'TlsVerificationOff',
  'timeout-abandons-operation',
  'TriStateBoolean',
  'BooleanFlagParameter',
  'ParameterMutation',
  'CompatibilityShim',
  'LegacyCalendarApi',
  'SwallowedInterrupt',
  'UriCreateDynamic',
  'UnclosedInlineResource',
  'UnquotedRegexValue',
  'ConfiguredRegexDelimiter',
  'PlainTextRegex',
  'RegexPartDefect',
  'BacktrackingRegex',
  'ProcessWaitWithoutTimeout',
  'UnguardedOptionList',
  'GrowingProcessArguments',
  'OperandDepthRecursion',
  'UnguardedCyclicRecursion',
  'UnguardedRecursionEntry',
  'ShrinkingWorklistJoin',
  'CacheAfterGuardFallback',
  'DepthOnlyWorklist',
  'QueueSearchedInLoop',
  'DestroyLeavesDescendants',
  'HeadCutErrorOutput',
  'KeywordRegexOverSource',
  'StderrAsFailure',
  'FutureWithoutException',
  'LogFormatArguments',
  'LogExceptionFirst',
  'LogPlaceholderSlip',
  'DatePatternLetterSlip',
  'ReplaceWithWrongLiteralKind',
  'UnsafeStopFlag',
  'CatchLogWithoutException',
  'CatchOnlyLogsOrReturnsDefault',
  'LogAndRethrow',
  'RecursiveMapUpdate',
  'DefaultTimeZone',
  'MixedTimeUnits',
  'EpochNarrowedToInt',
  'IntProductWidenedLate',
  'ReversedAssignableCheck',
  'MapValueCastToNumber',
  'CanonicalNameMayBeNull',
  'ClassLoadEffect',
  'LockOrderInversion',
  'InconsistentFieldLocking',
  'SpringUnusedContext',
  'SpringTransactionalHttpTest',
  'TaskOutlivesTryResource',
  'ReactorBlockingInOperator',
  'ReactorBlockInReactiveMethod',
  'ReactorBlockWithoutTimeout',
  'ReactorCleanupSkippedOnCancel',
  'ReactorResourceNotReleasedOnCancel',
  'ReactiveSubscribeAndReturn',
  'ReactiveEagerFallback',
  'UnboundedWait',
  'SpringProxySelfCall',
  'SpringProxyMethodVisibility',
  'TestClassWithoutTestCases',
  'test-only-export',
  'UnboundedFanOut',
  'UnboundedReactiveFanOut',
  'UnboundedThreadPool',
  'SpringUnreleasedResource',
  'SpringStartupCleanup',
  'HttpWithoutTimeout',
  'UnorderedQuery',
  'UnboundedQueryArray',
  'ConfigurationReadOutsideCompositionRoot',
  'SpringNullOnlyConfigCheck',
  'IoCallInLoop',
  'ListUsedAsSet',
  'LinearLookupInLoop',
  'SortForExtreme',
  'RedundantStreamStep',
  'NullMapValue',
  'HttpValueCase',
  'HandSplitHttpHeader',
  'PairSplitDropsRest',
  'DelimitedLookupKey',
  'HostPortColonSplit',
  'NewlineOnlyLineSplit',
  'SurrogateSplittingCut',
  'StreamedRowsCollected',
  'SpringDataFilterInQuery',
  'HardcodedSecret',
  'CredentialLiteral',
  'SecretInLog',
  'CleanupSkippedOnFailure',
  'PendingFuturesNotFailedOnClose',
  'TimerNotStoppedOnClose',
  'CachedFutureKeepsFailure',
  'CleanupLoopStopsOnFailure',
  'CloseDereferencesUnopenedField',
  'ConstructorLeaksResourceOnFailure',
  'CleanupThrowReplacesFailure',
  'PlainCollectionInConcurrentMap',
  'UnsynchronizedSharedCollection',
  'ConcurrentMapCheckThenAct',
  'AtomicGetThenSet',
  'EagerFallbackDoesIo',
  'PeekSkippedByCount',
  'RegexCompiledInLoop',
  'BigDecimalExactDivide',
  'ScheduledTaskStopsOnFailure',
  'RequestThreadLocalNotCleared',
  'ThreadLocalNeverRemoved',
  'BypassedCollaborator',
  'FutureJoinedWhereStarted',
  'LocalExecutorNeverShutDown',
  'ParallelStreamBlockingIo',
  'ParallelStreamInTransaction',
  'ParallelStreamSharedMutation',
  'SharedStatefulHelperField',
  'CallValueStoredInSharedField',
  'BufferNeverReleased',
  'PooledFieldNotReset',
  'HandleReleasedOnlyOnSuccess',
  'CachedEntityFieldNotSerializable',
  'CompletionWithoutFailurePath',
  'BlockingInCompletionStage',
  'RemoveByKeyDropsNewerValue',
  'ImmutableCollectionChanged',
  'CopyConstructorSharesCollection',
  'ToMapDuplicateKey',
  'HashOrderInOrderedOutput',
  'SortedRangeScan',
  'LoopInvariantCopy',
  'RepeatedKeyedScan',
  'ReplacingCollectionMerge',
  'FilteredPositionalPairing',
  'StatPerListedEntry',
  'ReadAllBeforePass',
  'WorkBeforeEarlyExit',
  'RepeatedCall',
  'SubtreeSearchPerAncestor',
  'RecursiveWalkPerVisitedNode',
  'ConstantLookupInLoop',
  'PerItemCacheGrowth',
  'JvmHeapWithoutGoal',
  'WholeListJsonText',
  'ScanPerCallOverFixedCollection',
  'CachePerInnerUnit',
  'UnboundedCollectionField',
  'OptionalOrElseGetNull',
  'NullableLibraryResult',
  'UrlPathUsedAsFile',
  'MkdirsResultAsFailure',
  'LoggerForOtherClass',
  'GeneratedMemberCycle',
  'GeneratedEqualsSkipsSuperclass',
  'HashCodeDisagreesWithEquals',
  'EqualsLeavesOutField',
  'CopyMethodDropsField',
  'SecretDigestEquals',
  'AnnotationAttributeNotResolved',
  'AssertNotNullWrongCheck',
  'LoopVariableUnused',
]);
const roots: string[] = [];
const RECEIPT_TEST_FILE = 'src/test/java/shop/ReceiptTest.java';
const RECEIPT_CONSOLE_FINDING = {
  tool: 'test-runtime',
  rule: 'test-console-output',
  path: '.',
  identity: 'console:a5705cd8f80bae4111f91e91',
  message: [
    'Tests print new console output: "receipt total drifted by <n> cents"',
    `(${RECEIPT_TEST_FILE}, test "printsTheDrift").`,
    'Fix the cause (for example a warning the code under test now logs, or a mock or thread that outlives the test),',
    'or allow a third-party message in "testConsole.allow" of nitpicker.config.json. If this is intended, add',
    `{"rule":"test-runtime/test-console-output","paths":["${RECEIPT_TEST_FILE}"],"reason":"..."}`,
    'to "exceptions" in nitpicker.config.json.',
  ].join(' '),
  classification: 'enforceable',
  tokens: ['receipt', 'total', 'drifted', 'by', '<n>', 'cents'],
  exception: {
    rule: 'test-runtime/test-console-output',
    paths: [RECEIPT_TEST_FILE],
    reason: '...',
  },
  exceptionList: 'exceptions',
};
const RECEIPT_TEST = `package shop;

import static org.assertj.core.api.Assertions.assertThat;

import java.util.List;
import org.junit.jupiter.api.Test;

class ReceiptTest {
  @Test
  void printsTheDrift() {
    System.err.println("receipt total drifted by 3 cents");
    assertThat(Prices.sum(List.of(1L, 2L))).isEqualTo(3L);
  }
}
`;
function copyWithout(...left: string[]): string {
  const root = path.join(mkdtempSync(path.join(tmpdir(), 'nitpicker-review-rules-')), 'shop');
  roots.push(path.dirname(root));
  cpSync(reviewFixture, root, { recursive: true });
  for (const name of left) {
    rmSync(path.join(root, name));
  }
  return root;
}
function markedReviewViolations(root: string): string[] {
  return readdirSync(path.join(root, 'src'), { recursive: true, encoding: 'utf8' })
    .filter((name) => name.endsWith('.java'))
    .flatMap((name) =>
      readFileSync(path.join(root, 'src', name), 'utf8')
        .split('\n')
        .flatMap((line, index) => {
          const rules = REVIEW_MARKER.exec(line)?.[1]?.split(', ') ?? [];
          return rules.map((rule) => `src/${name}:${String(index + 1)} ${rule}`);
        }),
    )
    .sort();
}
function reviewFindings(findings: readonly JavaFinding[]): JavaFinding[] {
  return findings.filter((finding) => REVIEW_RULES.has(finding.rule));
}
function located(findings: readonly JavaFinding[]): string[] {
  return findings
    .filter(({ tool }) => tool === 'pmd')
    .map(({ rule, path: file, location }) => `${file}:${String(location?.line)} ${rule}`)
    .sort();
}
function comparable(findings: readonly JavaFinding[]): string[] {
  return findings.map((finding) => JSON.stringify(finding)).sort();
}
function stableConsoleEmitters(findings: readonly JavaFinding[]): JavaFinding[] {
  return findings.map((finding) => {
    if (finding.rule !== 'test-console-output') {
      return finding;
    }
    const message = textOf(finding.message);
    const file = / \(([^,)]+)(?:, test "[^"]*")?\)(?=\. Fix the cause)/u.exec(message)?.[1];
    if (file === undefined) {
      return finding;
    }
    const original = finding['exception'];
    const exception =
      original === undefined
        ? undefined
        : {
            ...fieldsOf(original),
            paths: textsOf(fieldOf(original, 'paths')).map((entry) =>
              entry === file ? '<emitting source>' : entry,
            ),
          };
    return {
      ...finding,
      ...(exception === undefined ? {} : { exception }),
      message: message
        .replaceAll(file, '<emitting source>')
        .replace(/, test "[^"]*"/u, ', test "<emitting test>"'),
    };
  });
}
function consoleChange(build: JavaRunOptions, ...left: string[]): JavaFinding[] {
  const repository = copyWithout(...left);
  runGitIn(repository, 'init', '-q', '-b', 'main');
  runGitIn(repository, 'add', '-A');
  runGitIn(repository, 'commit', '-q', '-m', 'base');
  const filterTest = path.join(repository, 'src/test/java/shop/FilterTest.java');
  commitBranch(repository, 'receipt', {
    [RECEIPT_TEST_FILE]: RECEIPT_TEST,
    'src/test/java/shop/FilterTest.java': readFileSync(filterTest, 'utf8').replace('42', '43'),
  });
  const result = schemaChecked(
    runJavaDiff({ repositoryRoot: repository, requestedBaseRef: 'main', ...build }),
  );
  return result.newFindings.filter(({ rule }) => rule === 'test-console-output');
}
export {
  enabled,
  gradle,
  maven,
  fixture,
  CHECKSTYLE_VERSION,
  expectedViolations,
  reportedViolations,
  roots,
  copyWithout,
  markedReviewViolations,
  reviewFindings,
  located,
  comparable,
  stableConsoleEmitters,
  consoleChange,
  RECEIPT_CONSOLE_FINDING,
};
