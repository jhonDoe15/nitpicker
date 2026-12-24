import { expect, it } from 'vitest';
import { programOf } from '../../test-support/parser-program.mts';
import { booleanParts } from './boolean-leaves.mts';

it('knows no boolean part without type information', () => {
  const program = programOf('ready;');
  const isBoolean = booleanParts(program, undefined);
  const term = { kind: 'name', value: 'ready', children: [], range: [0, 5] as const };

  expect(isBoolean({ term })).toBe(false);
});
