import { expect, test } from 'vitest';
import { programOf } from '../../test-support/linted-program.mts';
import { childNodes } from './syntax.mts';

test('a node type without visitor keys has no children', () => {
  const program = programOf('call();');
  expect([...childNodes(program, {})]).toEqual([program]);
});
