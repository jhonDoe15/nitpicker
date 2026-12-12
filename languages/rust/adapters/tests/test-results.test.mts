import { describe, expect, it } from 'vitest';
import { parseLibtestOutput, parseNextestJunit } from './test-results.mts';

const LIBTEST = `
running 3 tests
test price::tests::takes_the_discount_off ... ok
test price::tests::fails ... FAILED
test price::tests::slow ... ignored, needs a database

failures:

---- price::tests::fails stdout ----

thread 'price::tests::fails' (5031) panicked at src/price.rs:21:9:
assertion \`left == right\` failed: wrong price

failures:
    price::tests::fails

test result: FAILED. 1 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
`;

const JUNIT = `<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="3">
  <testsuite name="shop" tests="3">
    <testcase name="price::tests::takes_the_discount_off" classname="shop" time="0.012"/>
    <testcase name="price::tests::fails" classname="shop" time="7.5">
      <failure message="panicked" type="test failure">thread &apos;price::tests::fails&apos; panicked at src/price.rs:21:9:
wrong price</failure>
    </testcase>
    <testcase name="price::tests::slow" classname="shop" time="0"><skipped/></testcase>
  </testsuite>
</testsuites>
`;

describe('parseLibtestOutput', () => {
  it('reads each test outcome and the captured output of each failure', () => {
    expect(parseLibtestOutput(LIBTEST)).toEqual([
      { name: 'price::tests::takes_the_discount_off', outcome: 'passed' },
      {
        name: 'price::tests::fails',
        outcome: 'failed',
        output:
          "thread 'price::tests::fails' (5031) panicked at src/price.rs:21:9:\nassertion `left == right` failed: wrong price",
      },
      { name: 'price::tests::slow', outcome: 'ignored' },
    ]);
  });

  it('reads a should_panic test', () => {
    const output = 'test price::tests::panics - should panic ... FAILED\n';

    expect(parseLibtestOutput(output)).toEqual([
      { name: 'price::tests::panics', outcome: 'failed', output: '' },
    ]);
  });
});

describe('parseNextestJunit', () => {
  it('reads each test outcome with its time', () => {
    const outcomes = parseNextestJunit(JUNIT);

    expect(
      outcomes.map(({ name, binary, outcome, output }) => ({ name, binary, outcome, output })),
    ).toEqual([
      { name: 'price::tests::takes_the_discount_off', binary: 'shop', outcome: 'passed' },
      {
        name: 'price::tests::fails',
        binary: 'shop',
        outcome: 'failed',
        output: "thread 'price::tests::fails' panicked at src/price.rs:21:9:\nwrong price",
      },
      { name: 'price::tests::slow', binary: 'shop', outcome: 'ignored' },
    ]);
    expect(outcomes[0]?.seconds).toBeCloseTo(0.012);
    expect(outcomes[1]?.seconds).toBeCloseTo(7.5);
    expect(outcomes[2]?.seconds).toBe(0);
  });

  it('leaves out the time when the report gives none or a blank one', () => {
    const report = `<testsuites><testsuite name="shop">
      <testcase name="a"/>
      <testcase name="b" time=" "/>
    </testsuite></testsuites>`;

    expect(parseNextestJunit(report)).toEqual([
      { name: 'a', outcome: 'passed' },
      { name: 'b', outcome: 'passed' },
    ]);
  });

  it('falls back to the failure message, then to nothing, when a failure has no text', () => {
    const report = `<testsuites><testsuite name="shop">
      <testcase name="a"><failure message="panicked"/></testcase>
      <testcase name="b"><error/></testcase>
    </testsuite></testsuites>`;

    expect(parseNextestJunit(report)).toEqual([
      { name: 'a', outcome: 'failed', output: 'panicked' },
      { name: 'b', outcome: 'failed', output: '' },
    ]);
  });

  it('names a test without a name by an empty string', () => {
    const report =
      '<testsuites><testsuite name="shop"><testcase time="1"/></testsuite></testsuites>';

    expect(parseNextestJunit(report)).toEqual([{ name: '', outcome: 'passed', seconds: 1 }]);
  });
});
