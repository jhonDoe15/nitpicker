import { describe, expect, it } from 'vitest';
import { callUntyped } from '../../values/boundaries/untyped-call.mts';
import { name } from '../test-support/build.mts';
import { numberAtom } from './atoms.mts';

describe('an atom of the solver', () => {
  it('is refused when the solver made it as another sort', () => {
    const encoding = {
      z3: { isArith: () => false },
      numbers: { const: () => 'a0' },
      atoms: new Map(),
      sameCalls: true,
    };

    expect(() => callUntyped(numberAtom, encoding, name('x'))).toThrow('was made as another sort');
  });
});
