import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { createGoContext } from '../go-steps.mts';
import { goTest, testRunFindings } from './go-test.mts';

const { temporaryRoot } = useGitFixtures();
const PACKAGE = 'example.com/shop';

function failure(name: string, output: string) {
  return { id: `${PACKAGE}.${name}`, package: PACKAGE, output };
}

function message(failures: ReturnType<typeof failure>[], snapshot = 'head') {
  const [finding] = testRunFindings({ failures, testsRan: true, buildFailures: [] }, snapshot);
  return String(finding?.message);
}

const STILL_RUN = 'the static analyzers ran, and coverage comes from the tests that ran.';

describe('the Go test run', () => {
  it('fails when the tests could not be started', () => {
    const root = temporaryRoot('go-test-');
    const context = createGoContext({
      projectRoot: root,
      reportRoot: root,
      environment: {},
      spawn: () => ({ status: null, error: Object.assign(new Error('nope'), { code: 'EACCES' }) }),
    });
    expect(() => {
      goTest(context);
    }).toThrow('go test could not run: nope');
  });

  it('lists the first 20 failing tests of a base snapshot and counts the rest', () => {
    const failures = Array.from({ length: 22 }, (_, index) => failure(`Test${String(index)}`, ''));
    const text = message(failures, 'base');
    const listed = Array.from({ length: 20 }, (_, index) => `  ${PACKAGE}.Test${String(index)}`);
    expect(text).toBe(
      [
        'Tests fail in the base snapshot. Make each failing test pass:',
        ...listed,
        '  and 2 more',
        'The static analyzers ran as usual; coverage comes from the tests that ran.',
      ].join('\n'),
    );
  });

  it('takes the reason from the Error line of a testify failure that has no message', () => {
    const output = '    cart_test.go:12:\n        Error:      Not equal:\n';
    expect(message([failure('TestTotal', output)])).toBe(
      `1 test fails; ${STILL_RUN} Fix the tests and rerun:\n  cart_test.go:12 > ${PACKAGE}.TestTotal: Not equal`,
    );
  });

  it('names a failing test that printed nothing', () => {
    expect(message([failure('TestQuiet', '')])).toBe(
      `1 test fails; ${STILL_RUN} Fix the tests and rerun:\n  ${PACKAGE}.TestQuiet`,
    );
  });
});

describe('a Go test run that fails before any test', () => {
  it('is a tool failure when it printed no event', () => {
    const root = temporaryRoot('go-test-');
    const context = createGoContext({
      projectRoot: root,
      reportRoot: root,
      environment: {},
      spawn: () => ({ status: 1 }),
    });

    expect(() => {
      goTest(context);
    }).toThrow('go test exited 1');
  });
});
