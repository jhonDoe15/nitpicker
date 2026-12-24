import { describe, expect, it } from 'vitest';
import { checkedRunValue, warningNames } from './coverage-values.mts';

function refusal(key: string, shown: string, expected: string): Error {
  return new Error(
    `The coverage config setup.cfg sets run ${key} = ${shown}, but coverage takes ${expected}: fix it, or remove "project" from tools.coverage.precedence`,
  );
}

describe('a run value of the project coverage config', () => {
  it.each([
    ['timid', true, 'True'],
    ['timid', false, 'False'],
    ['sigterm', ' ON ', 'True'],
    ['cover_pylib', 'No', 'False'],
    ['sigterm', 0, 'False'],
    ['core', ' sysmon ', 'sysmon'],
    ['dynamic_context', 'test_function', 'test_function'],
  ])('writes %s = %j as %s', (key, value, written) => {
    expect(checkedRunValue('setup.cfg', key, value)).toBe(written);
  });

  it.each([
    ['timid', 'maybe', '"maybe"', 'true or false'],
    ['core', 1, '1', 'ctrace, pytrace, sysmon'],
    ['core', 'jit', '"jit"', 'ctrace, pytrace, sysmon'],
  ])('refuses %s = %j', (key, value, shown, expected) => {
    expect(() => checkedRunValue('setup.cfg', key, value)).toThrow(refusal(key, shown, expected));
  });

  it('keeps warning names and refuses anything else', () => {
    expect(warningNames('setup.cfg', ['no-data-collected', 'module_not_measured'])).toEqual([
      'no-data-collected',
      'module_not_measured',
    ]);
    expect(() => warningNames('setup.cfg', ['ok', 'a b'])).toThrow(
      refusal('disable_warnings', '"a b"', 'warning names'),
    );
  });
});
