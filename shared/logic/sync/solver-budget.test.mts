import { describe, expect, it } from 'vitest';
import { binary, name, not, number } from '../test-support/build.mts';
import { solverBudget } from './budget.mts';
import { counterexampleSync, decideSync } from './decide-sync.mts';

const count = name('budgeted');
const conditions = [not(binary('>', count, number('10')))];
const query = binary('>', count, number('20'));

describe('the solver budget of a unit', () => {
  it('answers open once the runs it allows are spent, and a repeated question costs nothing', () => {
    const budget = solverBudget(1);

    expect(decideSync(conditions, query, { budget })).toBe('false');
    expect(budget.remaining()).toBe(0);
    expect(decideSync(conditions, query, { budget })).toBe('false');
    expect(decideSync([], binary('>', count, number('30')), { budget })).toBe('open');
    expect(counterexampleSync([], binary('>', count, number('31')), { budget })).toBeUndefined();
  });
});
