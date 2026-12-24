import { describe, expect, it } from 'vitest';
import {
  baseMoves,
  canonicalCycleIdentity,
  comparisonKey,
} from '../../../comparison/fingerprint.mts';

const finding = (path: string, identity: string) => ({
  path,
  identity,
  tool: 't',
  rule: 'r',
  classification: 'enforceable',
});

describe('finding identities across packages', () => {
  const moves = baseMoves(new Map(), {
    baseToHeadPackages: new Map([
      ['old', 'new'],
      ['other', 'moved'],
    ]),
  });

  it('keeps the path of a package edge reported outside its source package', () => {
    expect(comparisonKey(finding('package.json', 'package-edge:old->other'), moves)).toBe(
      comparisonKey(finding('package.json', 'package-edge:new->moved')),
    );
  });

  it('orders a pair of files and reports it on the other member', () => {
    expect(comparisonKey(finding('b.ts', 'pair:b.ts|a.ts'))).toBe(
      comparisonKey(finding('a.ts', 'pair:a.ts|b.ts')),
    );
  });

  it('keeps the text after a cycle and rotates its members', () => {
    expect(comparisonKey(finding('b', 'cycle:b>a|x'))).toBe(
      comparisonKey(finding('a', 'cycle:a>b|x')),
    );
  });
});

describe('a cycle identity', () => {
  it('rejects a cycle without edges', () => {
    expect(() => canonicalCycleIdentity([])).toThrow(
      new TypeError('A cycle identity requires at least one directed edge'),
    );
  });

  it('rejects an edge without both paths', () => {
    expect(() => canonicalCycleIdentity([{ source: 'a' }])).toThrow(
      new TypeError('Cycle edge 0 must contain source and target paths'),
    );
  });
});
