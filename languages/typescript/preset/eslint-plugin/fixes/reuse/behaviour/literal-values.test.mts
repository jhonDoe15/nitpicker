import { describe, expect, it } from 'vitest';
import { literalValue } from '../../reuse/literal-values.mts';
import { probed } from '../../support/test-support/probe.mts';

function valueOf(text: string): unknown {
  const [found] = probed(`const v = ${text};`, 'VariableDeclarator > *.init', (node) =>
    literalValue(node),
  );
  return found;
}

describe('literalValue', () => {
  it.each([
    ["'en'", 'en'],
    ['`en`', 'en'],
    ['-2', -2],
    ['+2', 2],
    ["['en', 'de' as const]", ['en', 'de']],
    ["{ style: 'unit', 'unit': 'day' } satisfies object", { style: 'unit', unit: 'day' }],
  ])('reads %s', (text, value) => {
    expect(valueOf(text)).toStrictEqual({ value });
  });

  it.each([
    'name',
    '!2',
    "-'2'",
    '-limit',
    '/en/',
    '1n',
    '`en-${region}`',
    "['en', , 'de']",
    "['en', locale]",
    '{ ...rest }',
    '{ [key]: 1 }',
    '{ 1: 2 }',
    '{ get unit() { return 1; } }',
    '{ unit() {} }',
    '{ __proto__: 1 }',
    '{ unit: name }',
  ])('reads no value from %s', (text) => {
    expect(valueOf(text)).toBeUndefined();
  });
});
