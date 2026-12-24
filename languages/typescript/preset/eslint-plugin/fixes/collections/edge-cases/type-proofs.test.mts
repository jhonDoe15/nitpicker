import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probe-calls.mts';
import { hasObjectFromEntries, isPrimitiveKey } from '../reduce/type-proofs.mts';
import { readsAccessor } from '../support/receivers.mts';

const read = 'a.b;';

describe('proofs that need type information', () => {
  it('cannot call a key primitive without types', () => {
    expect(probed({ code: read, selector: 'MemberExpression' }, isPrimitiveKey)).toStrictEqual([
      false,
    ]);
  });

  it('cannot promise Object.fromEntries without types', () => {
    expect(
      probed({ code: read, selector: 'MemberExpression' }, hasObjectFromEntries),
    ).toStrictEqual([false]);
  });

  it('assumes a member read may run an accessor without types', () => {
    expect(probed({ code: read, selector: 'MemberExpression' }, readsAccessor)).toStrictEqual([
      true,
    ]);
  });
});
