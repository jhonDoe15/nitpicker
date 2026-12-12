const { describe: suite, it: check } = require('vitest');

suite('required api', () => {
  check('required test has no assertion', () => {});
});

function local() {
  const it = (name: string, run: () => void) => run();
  it('a local it is no test', () => {});
}

test('a test with a context', ({ expect: contextual }) => {
  contextual(1).toBe(1);
});

test('a named context', (context) => {
  context.expect(1).toBe(1);
});

describe.each`
  a    | b
  ${1} | ${2}
`('table $a', ({ a, b }) => {
  test('adds', () => {
    expect(a + b).toBe(3);
  });
  test('adds', () => {
    expect(a + b).toBe(3);
  });
});

fdescribe('focused', () => {
  test('one', () => {});
  test('one', () => {});
});
xdescribe('skipped', () => {});
bench('benchmark', () => {});
