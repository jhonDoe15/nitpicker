import { describe, expect, it } from 'vitest';
import { identifier } from '../../near-duplicates/test-support/trees.mts';
import { make } from '../../near-duplicates/tree/nodes.mts';
import { resultSlipFindings } from './slip-findings.mts';

const CONTEXT = { analyzerName: 'facts', isExcepted: () => false };

describe('a slip in a node without source text', () => {
  it('is told apart by its line', () => {
    const member = make('member', [identifier('a')], { value: 'compareTo' });
    const one = make('literal', [], { literal: 'number', value: '1' });
    const call = make('call', [member, identifier('b')]);
    const compared = make('binary', [call, one], { value: '==', start: 4 });
    const tree = make('function', [make('block', [compared])]);
    const units = [{ file: 'A.kt', name: 'f()', tree }];

    expect(resultSlipFindings(units, CONTEXT).map(({ identity }) => identity)).toEqual([
      'result-slip:A.kt#f():4#1',
    ]);
  });
});
