import { describe, expect, it } from 'vitest';
import { callUntyped, findingsOf, javaPolicyOf, trackedFindingsOf } from './java-values.mts';

const BARE = { tool: 'pmd', rule: 'Rule', path: 'A.java' };
const TRACKED = { ...BARE, identity: 'A', message: 'Fix it.', classification: 'enforceable' };

describe('typed values from untyped code', () => {
  it('keeps the entries that are findings, and only fully tracked ones where tracking needs it', () => {
    const rows = [BARE, TRACKED, { tool: 'pmd' }, null, 'text'];

    expect(findingsOf(rows)).toEqual([BARE, TRACKED]);
    expect(trackedFindingsOf(rows)).toEqual([TRACKED]);
  });

  it('answers no findings for a value that is not a list', () => {
    expect([findingsOf({ findings: [BARE] }), trackedFindingsOf(undefined)]).toEqual([[], []]);
  });

  it('refuses to call a value that is not a function', () => {
    expect(() => callUntyped(TRACKED)).toThrow(new TypeError('callUntyped needs a function'));
  });

  it('refuses a policy whose preset is no text', () => {
    expect(() => javaPolicyOf({ preset: 1 })).toThrow('The Java policy needs text in');
  });
});
