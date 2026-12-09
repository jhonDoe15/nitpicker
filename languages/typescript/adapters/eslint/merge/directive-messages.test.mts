import { describe, expect, it } from 'vitest';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { unusedDirectiveMessage, unusedRuleIds, withUnusedRules } from './directive-messages.mts';

const ONE = "Unused eslint-disable directive (no problems were reported from 'a').";

function finding(message: string): Finding {
  return {
    tool: 'eslint-lint',
    rule: 'eslint/unused-disable-directive',
    path: 'src/a.ts',
    identity: `message:${message}|occurrence:1`,
    message,
    classification: 'enforceable',
    location: { line: 1, column: 1 },
  };
}

describe('unused directive messages', () => {
  it('extracts the rule ids of a message', () => {
    expect(
      unusedRuleIds("Unused eslint-disable directive (no problems were reported from 'a' or 'b')."),
    ).toEqual(['a', 'b']);
  });

  it('extracts nothing from unrelated messages', () => {
    expect(unusedRuleIds('Something else')).toEqual([]);
  });

  it('formats one, two and many rules', () => {
    expect([
      unusedDirectiveMessage(['a']),
      unusedDirectiveMessage(['b', 'a']),
      unusedDirectiveMessage(['c', 'a', 'b']),
    ]).toEqual([
      ONE,
      "Unused eslint-disable directive (no problems were reported from 'a' or 'b').",
      "Unused eslint-disable directive (no problems were reported from 'a', 'b', or 'c').",
    ]);
  });

  it('keeps a finding whose message already matches', () => {
    const original = finding(ONE);
    expect(withUnusedRules(original, ['a'])).toBe(original);
  });

  it('rewrites the message and identity of a differing finding', () => {
    expect(withUnusedRules(finding(ONE), ['a', 'b'])).toEqual(
      finding("Unused eslint-disable directive (no problems were reported from 'a' or 'b')."),
    );
  });
});
