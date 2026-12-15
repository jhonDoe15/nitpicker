import { describe, expect, it } from 'vitest';
import { lambdasOf } from './deferred-code.mts';

// The walk back from an arrow can reach the start of the text, which only a bare snippet does.
describe('lambdasOf', () => {
  it('reads an arrow at the start of the text as a lambda and a case arrow as a switch rule', () => {
    expect(lambdasOf('kettle -> brew(kettle)')).toEqual([[7, 22]]);
    expect(lambdasOf('case SPOUT -> pour();')).toEqual([]);
  });
});
