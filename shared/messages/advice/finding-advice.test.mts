import { describe, expect, it } from 'vitest';
import { withGrowthAdvice, withWorseMessage } from './finding-advice.mts';

const finding = {
  tool: 't',
  rule: 'r',
  path: 'a.ts',
  identity: 'i',
  classification: 'enforceable',
  message: 'Too long.',
};

describe('advice for a finding that has no ratchet texts', () => {
  it('keeps it as it is when it got worse', () => {
    expect(withWorseMessage(finding, 3)).toBe(finding);
  });

  it('refuses to add growth advice that is missing', () => {
    expect(() => withGrowthAdvice(finding, 3)).toThrow(new TypeError('growthAdvice is missing'));
  });
});
