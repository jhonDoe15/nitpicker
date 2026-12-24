import { describe, expect, it } from 'vitest';
import { parseTestEvents } from './test-events.mts';
import { testRunFindings } from '../tests/go-test.mts';

const event = (fields: object) => JSON.stringify({ Time: '2026-10-22T20:10:48Z', ...fields });

const RUN = [
  event({ Action: 'start', Package: 'example.com/shop' }),
  event({ Action: 'run', Package: 'example.com/shop', Test: 'TestTotal' }),
  event({ Action: 'pass', Package: 'example.com/shop', Test: 'TestTotal', Elapsed: 0.2 }),
  event({ Action: 'run', Package: 'example.com/shop', Test: 'TestPrice' }),
  event({ Action: 'run', Package: 'example.com/shop', Test: 'TestPrice/zero' }),
  event({
    Action: 'output',
    Package: 'example.com/shop',
    Test: 'TestPrice/zero',
    Output: '=== RUN   TestPrice/zero\n',
  }),
  event({
    Action: 'output',
    Package: 'example.com/shop',
    Test: 'TestPrice/zero',
    Output: '    price_test.go:12: got 1, want 0\n',
  }),
  event({ Action: 'fail', Package: 'example.com/shop', Test: 'TestPrice/zero', Elapsed: 0 }),
  event({ Action: 'fail', Package: 'example.com/shop', Test: 'TestPrice', Elapsed: 0 }),
  event({ Action: 'skip', Package: 'example.com/shop', Test: 'TestLater', Elapsed: 0 }),
  event({ Action: 'fail', Package: 'example.com/shop', Elapsed: 0.3 }),
  'go: downloading example.com/dep v1.0.0',
  event({
    ImportPath: 'example.com/shop/broken',
    Action: 'build-output',
    Output: 'broken.go:3:1: syntax error\n',
  }),
  event({ ImportPath: 'example.com/shop/broken', Action: 'build-fail' }),
  event({
    Action: 'fail',
    Package: 'example.com/shop/broken',
    Elapsed: 0,
    FailedBuild: 'example.com/shop/broken',
  }),
  event({ Action: 'output', Package: 'example.com/shop/boot', Output: 'panic: missing config\n' }),
  event({ Action: 'fail', Package: 'example.com/shop/boot', Elapsed: 0.1 }),
].join('\n');

describe('parseTestEvents', () => {
  const parsed = parseTestEvents(RUN);
  const aboutTwoTenths: unknown = expect.closeTo(0.2);

  it('lists every finished test with its time and outcome', () => {
    expect(parsed.tests).toEqual([
      {
        package: 'example.com/shop',
        name: 'TestTotal',
        seconds: aboutTwoTenths,
        outcome: 'passed',
      },
      { package: 'example.com/shop', name: 'TestPrice/zero', seconds: 0, outcome: 'failed' },
      { package: 'example.com/shop', name: 'TestPrice', seconds: 0, outcome: 'failed' },
      { package: 'example.com/shop', name: 'TestLater', seconds: 0, outcome: 'skipped' },
    ]);
    expect(parsed.testsRan).toBe(true);
  });

  it('keeps the deepest failing test and package failures no test explains, never build failures', () => {
    expect(parsed.failures.map(({ id }) => id)).toEqual([
      'example.com/shop.TestPrice/zero',
      'example.com/shop/boot',
    ]);
    expect(parsed.buildFailures).toEqual(['example.com/shop/broken']);
  });

  it('quotes the unfinished tests of a package that timed out, next to a failing subpackage', () => {
    const timedOut = parseTestEvents(
      [
        event({ Action: 'run', Package: 'example.com/shop/slow', Test: 'TestHang' }),
        event({
          Action: 'output',
          Package: 'example.com/shop/slow',
          Test: 'TestHang',
          Output: 'panic: test timed out after 3s\n',
        }),
        event({ Action: 'output', Package: 'example.com/shop/slow', Output: 'FAIL\n' }),
        event({ Action: 'fail', Package: 'example.com/shop/slow', Elapsed: 3 }),
        event({ Action: 'run', Package: 'example.com/shop/slow/sub', Test: 'TestSub' }),
        event({ Action: 'fail', Package: 'example.com/shop/slow/sub', Test: 'TestSub' }),
        event({ Action: 'fail', Package: 'example.com/shop/slow/sub', Elapsed: 0 }),
      ].join('\n'),
    );
    expect(timedOut.failures).toEqual([
      {
        id: 'example.com/shop/slow',
        package: 'example.com/shop/slow',
        output: 'panic: test timed out after 3s\nFAIL\n',
      },
      { id: 'example.com/shop/slow/sub.TestSub', package: 'example.com/shop/slow/sub', output: '' },
    ]);
  });

  it('strips race reports from failures and keeps each package and test that printed one', () => {
    const race = [
      '==================\n',
      'WARNING: DATA RACE\n',
      'Write at 0x00c000012318 by goroutine 8:\n',
      '==================\n',
      '    testing.go:1490: race detected during execution of test\n',
    ];
    const output = (Test: string, lines: readonly string[]) =>
      lines.map((Output) => event({ Action: 'output', Package: 'example.com/shop', Test, Output }));
    const raced = parseTestEvents(
      [
        event({ Action: 'run', Package: 'example.com/shop', Test: 'TestCart' }),
        event({ Action: 'run', Package: 'example.com/shop', Test: 'TestCart/add' }),
        ...output('TestCart/add', race),
        event({ Action: 'fail', Package: 'example.com/shop', Test: 'TestCart/add' }),
        event({ Action: 'fail', Package: 'example.com/shop', Test: 'TestCart' }),
        event({ Action: 'run', Package: 'example.com/shop', Test: 'TestTotal' }),
        ...output('TestTotal', [...race, '    cart_test.go:9: got 1, want 2\n']),
        event({ Action: 'fail', Package: 'example.com/shop', Test: 'TestTotal' }),
        event({ Action: 'fail', Package: 'example.com/shop', Elapsed: 0.1 }),
      ].join('\n'),
    );
    expect(raced.failures).toEqual([
      { id: 'example.com/shop.TestCart/add', package: 'example.com/shop', output: '' },
      {
        id: 'example.com/shop.TestTotal',
        package: 'example.com/shop',
        output: '    cart_test.go:9: got 1, want 2\n',
      },
    ]);
    expect(raced.raceOutputs.map(({ package: name, test }) => `${name} ${test}`)).toEqual([
      'example.com/shop TestCart/add',
      'example.com/shop TestTotal',
    ]);
  });

  it('keeps a parent test that failed on its own next to a failing subtest', () => {
    const parsed = parseTestEvents(
      [
        event({ Action: 'run', Package: 'example.com/shop', Test: 'TestCart' }),
        event({ Action: 'fail', Package: 'example.com/shop', Test: 'TestCart/add' }),
        event({
          Action: 'output',
          Package: 'example.com/shop',
          Test: 'TestCart',
          Output: '    cart_test.go:20: parent check\n',
        }),
        event({ Action: 'fail', Package: 'example.com/shop', Test: 'TestCart' }),
      ].join('\n'),
    );
    expect(parsed.failures.map(({ id }) => id)).toEqual([
      'example.com/shop.TestCart/add',
      'example.com/shop.TestCart',
    ]);
  });

  it('turns failures into one tool error that quotes what each test printed', () => {
    expect(testRunFindings(parsed, 'base')).toEqual([
      {
        tool: 'tests',
        rule: 'tests-failed',
        path: '.',
        identity: 'tests-failed',
        message: [
          'Tests fail in the base snapshot. Make each failing test pass:',
          '  example.com/shop.TestPrice/zero',
          '    price_test.go:12: got 1, want 0',
          '  example.com/shop/boot',
          '    panic: missing config',
          'The static analyzers ran as usual; coverage comes from the tests that ran.',
        ].join('\n'),
        classification: 'tool-error',
      },
    ]);
  });

  it('leads the head failure with the count and what still ran', () => {
    const [finding] = testRunFindings(parsed, 'head');

    expect(finding?.message.split('\n')).toEqual([
      '2 tests fail; the static analyzers ran, and coverage comes from the tests that ran. ' +
        'Fix the tests and rerun:',
      '  price_test.go:12 > example.com/shop.TestPrice/zero: got 1, want 0',
      '  example.com/shop/boot: panic: missing config',
    ]);
  });

  it('reads the expected and actual values of a testify failure', () => {
    const output = [
      '    cart_test.go:9: ',
      '        \tError Trace:\t/work/shop/cart_test.go:9',
      '        \tError:      \tNot equal: ',
      '        \t            \texpected: 4',
      '        \t            \tactual  : 3',
      '        \tTest:       \tTestTotal',
      '',
    ].join('\n');
    const failures = [{ id: 'example.com/shop.TestTotal', package: 'example.com/shop', output }];
    const [finding] = testRunFindings({ failures, testsRan: true, buildFailures: [] }, 'head');

    expect(finding?.message.split('\n').slice(1)).toEqual([
      '  cart_test.go:9 > example.com/shop.TestTotal: Not equal',
      '    expected: 4',
      '    received: 3',
    ]);
  });

  it('takes the first located line that has a message', () => {
    const output = '    helper_test.go:5: \n    cart_test.go:9: boom\n';
    const failures = [{ id: 'example.com/shop.TestTotal', package: 'example.com/shop', output }];
    const [finding] = testRunFindings({ failures, testsRan: true, buildFailures: [] }, 'head');

    expect(finding?.message.split('\n').slice(1)).toEqual([
      '  cart_test.go:9 > example.com/shop.TestTotal: boom',
    ]);
  });

  it('lists at most fifty failing tests and counts the rest', () => {
    const failures = Array.from({ length: 52 }, (_, index) => ({
      id: `example.com/shop.Test${String(index)}`,
      package: 'example.com/shop',
      output: 'cart_test.go:9: boom\n',
    }));
    const lines = testRunFindings({ failures, testsRan: true, buildFailures: [] }, 'head')[0]
      ?.message.split('\n')
      .slice(1);

    expect(lines).toEqual([
      ...failures.slice(0, 50).map(({ id }) => `  cart_test.go:9 > ${id}: boom`),
      '  and 2 more',
    ]);
  });

  it('reports a module where no test ran, unless a build failure stopped them', () => {
    const none = parseTestEvents(
      event({ Action: 'pass', Package: 'example.com/shop', Elapsed: 0 }),
    );
    expect(testRunFindings(none).map(({ rule }) => rule)).toEqual(['no-tests-ran']);
    expect(testRunFindings({ ...none, buildFailures: ['example.com/shop'] })).toEqual([]);
  });

  it('keeps a line that is not valid JSON and defaults the fields an event leaves out', () => {
    const parsed = parseTestEvents(
      [
        '{broken',
        event({ Action: 'pass', Test: 'TestAlone' }),
        event({ Action: 'output', Package: 'example.com/shop [example.com/shop.test]' }),
        event({ Package: 'example.com/shop' }),
      ].join('\n'),
    );
    expect(parsed.tests).toEqual([
      { package: '', name: 'TestAlone', seconds: 0, outcome: 'passed' },
    ]);
    expect(parsed.outputs).toEqual([{ package: 'example.com/shop', test: '', output: '' }]);
    expect(parsed.testsRan).toBe(false);
  });
});

describe('Go tests that end early or untimed', () => {
  it('keeps the output of a package whose unfinished test printed nothing', () => {
    const run = parseTestEvents(
      [
        event({ Action: 'run', Package: 'example.com/shop', Test: 'TestHang' }),
        event({ Action: 'output', Package: 'example.com/shop', Output: 'panic: boom\n' }),
        event({ Action: 'fail', Package: 'example.com/shop' }),
      ].join('\n'),
    );
    expect(run.failures).toEqual([
      { id: 'example.com/shop', package: 'example.com/shop', output: 'panic: boom\n' },
    ]);
  });

  it('times a test that reports no duration as instant', () => {
    const run = parseTestEvents(event({ Action: 'pass', Package: 'a', Test: 'TestA' }));
    expect(run.tests).toEqual([{ package: 'a', name: 'TestA', seconds: 0, outcome: 'passed' }]);
  });
});
