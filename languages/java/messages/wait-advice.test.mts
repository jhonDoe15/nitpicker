import { FIXED_SLEEP_RULE } from '../catalog/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import { AWAITILITY_ADVICE, withWaitAdvice } from './wait-advice.mts';
import { applyRuleMessages } from './rule-messages.mts';
import { exceptionHint } from '../../../shared/rules/exceptions.mts';
import { defined } from '../builds/test-support/defined.mts';
import { temporaryProjectMaker } from '../../../core/test-support/temporary-roots.mts';

const hintFor: (rule: string, path: string) => string = exceptionHint;

const sleep = {
  tool: 'pmd',
  rule: FIXED_SLEEP_RULE,
  path: 'src/test/java/shop/OrderTest.java',
  identity: 'sleep',
  message:
    'A fixed wait makes the test slow and flaky. Wait on the condition: check it in a while loop.',
  classification: 'enforceable',
};
const other = { ...sleep, rule: 'NegativeWaitInTest', message: 'Do not prove absence by waiting.' };

const timedWait = (check: string): string =>
  'A timed wait, join(ms) or wait(ms), returns as soon as the thread ends or is notified, so it ' +
  'does not slow a passing test, but it also returns when the time runs out, and the test then ' +
  `goes on as if the wait had succeeded. Check the outcome: ${check}; call wait(ms) only in a ` +
  'loop that checks its condition against a deadline.';
const JOIN_CHECK =
  'assertThat(thread.join(Duration.ofSeconds(5))).isTrue() for a thread, or assert the result of ' +
  'CountDownLatch.await(5, SECONDS)';
const AWAIT_CHECK =
  'await().atMost(Duration.ofSeconds(5)).until(() -> !thread.isAlive()) with Awaitility, which ' +
  `the project's tests use, or ${JOIN_CHECK}`;

const projectWith = temporaryProjectMaker('nitpicker-wait-advice-');

describe('withWaitAdvice', () => {
  it('names Awaitility when the project has it on the test classpath', () => {
    const [advised, untouched] = withWaitAdvice([sleep, other], {
      manifest: { testAwaitility: true },
    });

    expect(AWAITILITY_ADVICE).toBe(
      'A fixed wait makes the test slow and flaky. Wait on the condition with Awaitility, which ' +
        "the project's tests use: await().atMost(Duration.ofSeconds(5)).until(...) with the real " +
        'condition, not pollDelay(...).until(() -> true); verify(mock, timeout(1000)) for a mock. ' +
        'A sleep in a mock answer or a thread body is allowed.',
    );
    expect(advised?.message).toBe(AWAITILITY_ADVICE);
    expect(applyRuleMessages([defined(advised)])[0]?.message).toBe(
      `${defined(advised).message} ${hintFor('pmd/FixedSleepInTest', sleep.path)}`,
    );
    expect(untouched).toBe(other);
  });

  it('keeps the deadline poll advice without Awaitility', () => {
    expect(withWaitAdvice([sleep], { manifest: { testAwaitility: false } })).toEqual([sleep]);
    expect(withWaitAdvice([sleep], { manifest: {} })).toEqual([sleep]);
  });

  it('names Awaitility when a Java or Kotlin test imports it', () => {
    const java = projectWith({
      'src/test/java/shop/OrderTest.java':
        'package shop;\n\nimport static org.awaitility.Awaitility.await;\n',
    });
    const kotlin = projectWith({
      'src/test/kotlin/shop/OrderTest.kt': 'package shop\n\nimport org.awaitility.kotlin.await\n',
    });
    const javaRoots = { testSourceRoots: ['src/test/java'] };
    const kotlinRoots = { testSourceRoots: [], kotlinTestSourceRoots: ['src/test/kotlin'] };

    expect(withWaitAdvice([sleep], { manifest: javaRoots, projectRoot: java })[0]?.message).toBe(
      AWAITILITY_ADVICE,
    );
    expect(
      withWaitAdvice([sleep], { manifest: kotlinRoots, projectRoot: kotlin })[0]?.message,
    ).toBe(AWAITILITY_ADVICE);
  });

  it('does not count Awaitility named only in a comment or in main code', () => {
    const root = projectWith({
      'src/test/java/shop/OrderTest.java':
        'package shop;\n\n// import org.awaitility.Awaitility;\n',
      'src/main/java/shop/Order.java': 'package shop;\n\nimport org.awaitility.Awaitility;\n',
    });

    expect(
      withWaitAdvice([sleep], {
        manifest: { testSourceRoots: ['src/test/java'] },
        projectRoot: root,
      }),
    ).toEqual([sleep]);
  });
});

describe('withWaitAdvice for a timed wait', () => {
  const join = {
    ...sleep,
    path: 'src/test/java/shop/WorkerTest.java',
    location: { line: 4 },
  };
  const root = (): string =>
    projectWith({
      'src/test/java/shop/WorkerTest.java': [
        'package shop;',
        '',
        'class WorkerTest {',
        '  void runs() { worker.join(1000); lock.wait(5); }',
        '  void sleeps() { Thread.sleep(5); }',
        '}',
      ].join('\n'),
    });

  it('calls join(ms) and wait(ms) timed waits that return early and asks to check the outcome', () => {
    const [timed, fixed] = withWaitAdvice([join, { ...join, location: { line: 5 } }], {
      manifest: {},
      projectRoot: root(),
    });

    expect(timed?.message).toBe(timedWait(JOIN_CHECK));
    expect(fixed).toEqual({ ...join, location: { line: 5 } });
  });

  it('offers Awaitility for a timed wait when the tests use it', () => {
    const [timed] = withWaitAdvice([join], {
      manifest: { testAwaitility: true },
      projectRoot: root(),
    });

    expect(timed?.message).toBe(timedWait(AWAIT_CHECK));
  });
});
