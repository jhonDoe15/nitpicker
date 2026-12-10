import { describe, expect, it } from 'vitest';
import { testFindings } from './test-findings.mts';
import type { TestRun } from './cargo-tests.mts';
import type { RustSource } from '../rust-types.mts';

const RUN = { projectRoot: '/work', workspaceRoot: '/work', snapshot: 'head' };
const SOURCE: RustSource = {
  path: 'src/price.rs',
  text: 'pub fn price() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn slow() {}\n}\n',
  test: false,
  testLines: [[3, 7]],
};

function testRun(tests: TestRun['tests'], built = true): TestRun {
  return { runner: 'nextest', tests, built, branchCoverage: false };
}

describe('testFindings', () => {
  it('lists the failing tests with the place and the message of each panic', () => {
    const [finding] = testFindings(RUN, {
      testRun: testRun([
        {
          name: 'price::tests::fails',
          outcome: 'failed',
          output:
            "thread 'x' panicked at src/price.rs:21:9:\nwrong price\nnote: run with `RUST_BACKTRACE=1`",
        },
      ]),
      sources: [],
    });

    expect(finding?.rule).toBe('tests-failed');
    expect(finding?.classification).toBe('tool-error');
    expect(finding?.message).toBe(
      [
        '1 test fails; the other checks ran, and coverage comes from the tests that ran. Fix the tests and rerun:',
        '  src/price.rs:21 > price::tests::fails: wrong price',
      ].join('\n'),
    );
  });

  it('reports a run in which no test ran, unless the tests did not build', () => {
    expect(
      testFindings(RUN, { testRun: testRun([]), sources: [] }).map(({ rule }) => rule),
    ).toEqual(['no-tests-ran']);
    expect(testFindings(RUN, { testRun: testRun([], false), sources: [] })).toEqual([]);
  });

  it('reports a test over the unit limit at its function, in head runs only', () => {
    const slow = testRun([{ name: 'price::tests::slow', outcome: 'passed', seconds: 6.2 }]);

    const findings = testFindings(RUN, { testRun: slow, sources: [SOURCE] });

    expect(
      findings.map(({ tool, rule, path, location }) => [tool, rule, path, location?.line]),
    ).toEqual([['test-runtime', 'slow-test', 'src/price.rs', 6]]);
    expect(
      testFindings({ ...RUN, snapshot: 'base' }, { testRun: slow, sources: [SOURCE] }),
    ).toEqual([]);
  });

  it('places a slow test in the file its module path names', () => {
    const other = { ...SOURCE, path: 'src/cart.rs' };
    const slow = testRun([{ name: 'price::tests::slow', outcome: 'passed', seconds: 6.2 }]);

    const [finding] = testFindings(RUN, { testRun: slow, sources: [other, SOURCE] });

    expect(finding?.path).toBe('src/price.rs');
  });
});
