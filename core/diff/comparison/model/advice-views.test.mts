import { describe, expect, it } from 'vitest';
import { callUntyped } from '../../../../shared/values/boundaries/untyped-call.mts';
import { worseMessageOf } from './advice-views.mts';

describe('a finding with a worse message', () => {
  it('is refused when it lacks a field of a finding', () => {
    expect(() => callUntyped(worseMessageOf, { tool: 'structure' }, 1)).toThrow(
      new TypeError('worse message did not return a finding'),
    );
  });
});
