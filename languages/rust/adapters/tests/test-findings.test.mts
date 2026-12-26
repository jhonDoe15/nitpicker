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
  return { runner: 'nextest', tests, built, branchCoverage: false, coverage: '{}' };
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

  it('asks for no test of a crate without a single function', () => {
    const functionless = { ...testRun([]), coverage: undefined };

    expect(testFindings(RUN, { testRun: functionless, sources: [] })).toEqual([]);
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

  it('places a slow test at the first of two functions with its name', () => {
    const twice = { ...SOURCE, text: `${SOURCE.text}mod more {\n    fn slow() {}\n}\n` };
    const slow = testRun([{ name: 'price::tests::slow', outcome: 'passed', seconds: 6.2 }]);

    const findings = testFindings(RUN, { testRun: slow, sources: [twice] });

    expect(findings.map(({ location }) => location?.line)).toEqual([6]);
  });

  it('places a slow test in the file its module path names', () => {
    const other = { ...SOURCE, path: 'src/cart.rs' };
    const slow = testRun([{ name: 'price::tests::slow', outcome: 'passed', seconds: 6.2 }]);

    const [finding] = testFindings(RUN, { testRun: slow, sources: [other, SOURCE] });

    expect(finding?.path).toBe('src/price.rs');
  });

  it('lists the failures of a base snapshot with their output, the first twenty only', () => {
    const noisy = {
      name: 'a::noisy',
      outcome: 'failed' as const,
      output: 'first\n\nnote: run with `RUST_BACKTRACE=1` to see\nsecond',
    };
    const silent = { name: 'a::silent', outcome: 'failed' as const };
    const more = Array.from({ length: 20 }, (_, index) => ({
      name: `a::more${String(index)}`,
      outcome: 'failed' as const,
    }));

    const [finding] = testFindings(
      { ...RUN, snapshot: 'base' },
      { testRun: testRun([noisy, silent, ...more]), sources: [] },
    );

    expect(finding?.message).toBe(
      [
        'Tests fail in the base snapshot. Make each failing test pass:',
        '  a::noisy',
        '    first',
        '    second',
        '  a::silent',
        ...more.slice(0, 18).map(({ name }) => `  ${name}`),
        '  and 2 more',
        'The other checks ran as usual; coverage comes from the tests that ran.',
      ].join('\n'),
    );
  });

  it('lists every failure of a base snapshot when there are twenty or fewer', () => {
    const [finding] = testFindings(
      { ...RUN, snapshot: 'base' },
      { testRun: testRun([{ name: 'a::only', outcome: 'failed' }]), sources: [] },
    );

    expect(finding?.message).toBe(
      [
        'Tests fail in the base snapshot. Make each failing test pass:',
        '  a::only',
        'The other checks ran as usual; coverage comes from the tests that ran.',
      ].join('\n'),
    );
  });

  it('shows the first output line of a failure that did not panic at a place', () => {
    const [finding] = testFindings(RUN, {
      testRun: testRun([
        { name: 'a::killed', outcome: 'failed', output: 'killed by signal\nmore' },
        { name: 'a::empty', outcome: 'failed', output: 'panicked at src/a.rs:3:5:' },
        { name: 'a::mute', outcome: 'failed' },
      ]),
      sources: [],
    });

    expect(finding?.message).toBe(
      [
        '3 tests fail; the other checks ran, and coverage comes from the tests that ran. Fix the tests and rerun:',
        '  a::killed: killed by signal',
        '  src/a.rs:3 > a::empty: panicked at src/a.rs:3:5:',
        '  a::mute',
      ].join('\n'),
    );
  });

  it('reports no slow test for runs without a time, a failure, or a function to place it at', () => {
    const tests: TestRun['tests'] = [
      { name: 'price::tests::slow', outcome: 'failed', seconds: 9 },
      { name: 'price::tests::slow', outcome: 'passed' },
      { name: 'price::tests::absent', outcome: 'passed', seconds: 9 },
      { name: 'price::tests::not-a-name', outcome: 'passed', seconds: 9 },
    ];

    const findings = testFindings(RUN, { testRun: testRun(tests), sources: [SOURCE] });

    expect(findings.map(({ rule }) => rule)).toEqual(['tests-failed']);
  });

  it('places a slow test by its binary path and reports integration tests by their limit', () => {
    const integration = {
      ...SOURCE,
      path: 'tests/shop/price.rs',
      text: 'fn slow() {}\n',
      test: true,
      testLines: [],
    };
    const slow = testRun([
      { name: 'slow', outcome: 'passed', seconds: 6.2, binary: 'demo::price' },
    ]);

    const findings = testFindings(RUN, { testRun: slow, sources: [SOURCE, integration] });

    expect(findings.map(({ path, rule }) => [path, rule])).toEqual([['src/price.rs', 'slow-test']]);
  });
});
