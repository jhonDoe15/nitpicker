import { describe, expect, it } from 'vitest';
import { receiverValueCalls } from './calls/receiver-calls.mts';
import { repeatedPolicyDecisionFindings } from './decisions/repeated-policy-decision.mts';
import { designIndex, listSites } from './design-index.mts';
import { designReferenceProblem } from './schema/design-references.mts';
import { designItemProblem } from './schema/design-shapes.mts';
import { designFacts, fn, owner } from './test-support/design-facts.mts';

const orders = owner('src/orders.ts');

describe('the design index', () => {
  it('finds nothing for a missing id', () => {
    expect(designIndex(designFacts({})).callable(undefined)).toBeUndefined();
  });

  it('counts the sites it leaves out of a list', () => {
    expect(listSites(['a', 'b', 'c'], 2)).toBe('a, b and 1 more');
  });

  it('leaves out a call to a function without an owner', () => {
    const free = { ...fn(orders, 'load'), owner: undefined };
    const caller = fn(orders, 'run', { calls: [{ target: free.id, line: 3, receiver: 'db' }] });
    const index = designIndex(designFacts({ types: [orders], callables: [free, caller] }));

    expect(receiverValueCalls(caller, index)).toEqual([]);
  });

  it('passes over a decision on a type it does not know', () => {
    const decided = fn(orders, 'pick', {
      decisions: [{ subject: 'Gone.kind', groups: [['a', 'b']], line: 2 }],
    });
    const index = designIndex(designFacts({ types: [orders], callables: [decided] }));

    expect(repeatedPolicyDecisionFindings(index, () => [])).toEqual([]);
  });
});

describe('the references of design facts', () => {
  it('refuses a decision subject that is no text', () => {
    const facts = {
      types: [],
      callables: [{ id: 'a', decisions: [{ subject: 5 }] }],
    };

    expect(designReferenceProblem(facts)).toBe(
      'facts.callables[0].decisions[0].subject is 5, which is neither a type id nor "<type id>.<field>"',
    );
  });

  it('refuses an entry that is no object', () => {
    expect(designItemProblem('types', 5, 0)).toBe('facts.types[0] must be an object');
  });
});
