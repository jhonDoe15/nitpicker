import { describe, expect, it } from 'vitest';
import { classHeader, functionBlocks, withoutParamCalls } from '../python-blocks.mts';

function spans(text: string): [string, number, number, string][] {
  return functionBlocks(text).map(({ name, first, last, owner }) => [name, first, last, owner]);
}

describe('reading Python functions from source text', () => {
  it.each([
    ['a backslash continuation', 'total = 1 + \\\ndef_total\n\ndef test_a():\n    pass\n'],
    ['an unterminated string', 'name = "oops\n\n\ndef test_a():\n    pass\n'],
    ['an escaped character outside a string', 'x = a \\ b\n\n\ndef test_a():\n    pass\n'],
  ])('finds the function after %s', (_, text) => {
    expect(functionBlocks(text).map(({ name }) => name)).toEqual(['test_a']);
  });
  it('names no scope for a block that is neither a class nor a function', () => {
    expect(spans('if True:\n    def test_a():\n        pass\n')).toEqual([['test_a', 1, 2, '']]);
  });
  it('reads the header of a class by its chain of scopes', () => {
    const text = 'class Outer:\n    class Inner(\n        Base\n    ):\n        pass\n';

    expect(classHeader(text, 'Outer.Inner')).toBe('class Inner(\nBase\n):');
    expect(classHeader(text, 'Inner')).toBeUndefined();
  });
});

describe('leaving the pytest.param calls out of a decorator', () => {
  it.each([
    ['a call with a nested call', 'a, param(f(1), marks=x), b', 'a, , b'],
    ['a param inside a param', 'param(param(1), 2) + 3', ' + 3'],
    ['a call that never closes', 'a, param(1', 'a, '],
    ['no param call', 'mark.e2e', 'mark.e2e'],
  ])('drops %s', (_, text, expected) => {
    expect(withoutParamCalls(text)).toBe(expected);
  });
});
