import { describe, expect, it } from 'vitest';
import type { ReuseDefinition } from '../../facts/typed/reuse-module-types.mts';
import { keyTables } from './key-tables.mts';

function constant(tokens: readonly string[], kind = 'const'): ReuseDefinition {
  return {
    file: 'src/a/a.ts',
    name: 'TABLE',
    kind,
    line: 3,
    exported: true,
    exportNames: ['TABLE'],
    text: '',
    key: '',
    size: 10,
    lines: 1,
    literal: false,
    entry: false,
    used: true,
    tokens,
  };
}

function summary(definition: ReuseDefinition) {
  return keyTables(definition).map(({ name, keys, checked, uniform }) => ({
    name,
    keys,
    checked,
    uniform,
  }));
}

const BODY = ['{', 'a', ':', '1', ',', 'b', ':', '2', '}'];

describe('keyTables', () => {
  it('reads the keys of a constant object', () => {
    expect(summary(constant(['TABLE', '=', ...BODY]))).toEqual([
      { name: 'TABLE', keys: ['a', 'b'], checked: false, uniform: true },
    ]);
  });

  it.each([
    ['arrays', ['[', '1', ']'], true],
    ['arrays and numbers', ['1'], false],
  ])('compares the kinds of values: %s', (_, second, uniform) => {
    const value = ['{', 'a', ':', '[', ']', ',', 'b', ':', ...second, '}'];

    expect(summary(constant(['TABLE', '=', ...value]))[0]?.uniform).toBe(uniform);
  });

  it('leaves out what is not a constant', () => {
    expect(summary(constant(['TABLE', '=', ...BODY], 'function'))).toEqual([]);
  });

  it('counts a key without a value as a name', () => {
    expect(summary(constant(['TABLE', '=', '{', 'a', ':', '}']))).toEqual([
      { name: 'TABLE', keys: ['a'], checked: false, uniform: true },
    ]);
  });

  it('keeps a closer that closes nothing in the text around the object', () => {
    expect(summary(constant(['TABLE', ')', '=', ...BODY]))).toEqual([
      { name: 'TABLE', keys: ['a', 'b'], checked: false, uniform: true },
    ]);
  });

  it.each([
    [
      'a record of narrow keys without a second argument',
      ['Record', '<', '1:a', '|', '1:b', '>'],
      true,
    ],
    ['a record of wide keys', ['Record', '<', 'string', ',', 'number', '>'], false],
    ['a record of wide keys without a second argument', ['Record', '<', 'string', '>'], true],
  ])('reads %s as checked: %s', (_, type, checked) => {
    expect(summary(constant(['TABLE', ':', ...type, '=', ...BODY]))[0]?.checked).toBe(checked);
  });
});
