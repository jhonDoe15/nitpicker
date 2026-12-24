import { FIXED_SLEEP_RULE } from '../catalog/rules/review-rule-names.mts';
import { readFileSync } from 'node:fs';
import { fieldOf, textsOf } from '../../../shared/values/readers.mts';
import {
  offsetOf,
  pathInside,
  readJavaSource,
  sourceFilesUnder,
} from '../adapters/review-rules/java-sources.mts';

type WaitFinding = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
  readonly location?: { readonly line?: number } | undefined;
};
type WaitContext = { manifest?: unknown; projectRoot?: string | undefined };

export const AWAITILITY_ADVICE =
  "A fixed wait makes the test slow and flaky. Wait on the condition with Awaitility, which the project's tests use: await().atMost(Duration.ofSeconds(5)).until(...) with the real condition, not pollDelay(...).until(() -> true); verify(mock, timeout(1000)) for a mock. A sleep in a mock answer or a thread body is allowed.";
const TIMED_WAIT_ADVICE =
  'A timed wait, join(ms) or wait(ms), returns as soon as the thread ends or is notified, so it does not slow a passing test, but it also returns when the time runs out, and the test then goes on as if the wait had succeeded. Check the outcome: {check}; call wait(ms) only in a loop that checks its condition against a deadline.';
const TIMED_WAIT_CHECK =
  'assertThat(thread.join(Duration.ofSeconds(5))).isTrue() for a thread, or assert the result of CountDownLatch.await(5, SECONDS)';
const AWAITILITY_CHECK = `await().atMost(Duration.ofSeconds(5)).until(() -> !thread.isAlive()) with Awaitility, which the project's tests use, or ${TIMED_WAIT_CHECK}`;
const TIMED_WAIT = /\b(?:join|wait)\s*\(\s*[^)\s]/u;
const FIXED_WAIT = /\b(?:sleep|parkNanos)\s*\(/u;
const AWAITILITY_IMPORT = /^\s*import\s+(?:static\s+)?org\.awaitility\./mu;
const TEST_EXTENSIONS = ['.java', '.kt'];

function isFixedSleep(finding: WaitFinding): boolean {
  return finding.tool === 'pmd' && finding.rule === FIXED_SLEEP_RULE;
}

function importsAwaitility(projectRoot: string, manifest: unknown): boolean {
  const roots = [
    ...textsOf(fieldOf(manifest, 'testSourceRoots')),
    ...textsOf(fieldOf(manifest, 'kotlinTestSourceRoots')),
  ];
  return roots.some((root) =>
    sourceFilesUnder(pathInside(projectRoot, root), TEST_EXTENSIONS).some((file) =>
      AWAITILITY_IMPORT.test(readFileSync(file, 'utf8')),
    ),
  );
}

function isTimedWait(finding: WaitFinding, projectRoot: string | undefined): boolean {
  const text =
    projectRoot === undefined ? undefined : readJavaSource(pathInside(projectRoot, finding.path));
  const line = finding.location?.line;
  if (text === undefined || line === undefined) {
    return false;
  }
  const statement = String(text.slice(offsetOf(text, { line })).split(';')[0]);
  return TIMED_WAIT.test(statement) && !FIXED_WAIT.test(statement);
}

export function hasAwaitility({ manifest, projectRoot }: WaitContext): boolean {
  return (
    fieldOf(manifest, 'testAwaitility') === true ||
    (projectRoot !== undefined && importsAwaitility(projectRoot, manifest))
  );
}

export function timedWaitAdvice({ awaitility }: { awaitility: boolean }): string {
  return TIMED_WAIT_ADVICE.replace('{check}', awaitility ? AWAITILITY_CHECK : TIMED_WAIT_CHECK);
}

export function withWaitAdvice<Finding extends WaitFinding>(
  findings: Finding[],
  { manifest, projectRoot }: WaitContext,
): Finding[] {
  if (!findings.some(isFixedSleep)) {
    return findings;
  }
  const awaitility = hasAwaitility({ manifest, projectRoot });
  const timedWait = timedWaitAdvice({ awaitility });
  return findings.map((finding) => {
    if (!isFixedSleep(finding)) {
      return finding;
    }
    if (isTimedWait(finding, projectRoot)) {
      return { ...finding, message: timedWait };
    }
    return awaitility ? { ...finding, message: AWAITILITY_ADVICE } : finding;
  });
}
