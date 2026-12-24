import { describe, expect, it } from 'vitest';
import { comparisonKey } from '../fingerprint.mts';
import { packageMoves } from '../moved-names/qualified-names.mts';

function pairKey(file: string, identity: string): string {
  return comparisonKey({
    tool: 'jscpd',
    rule: 'duplicate',
    classification: 'enforceable',
    path: file,
    identity,
  });
}

describe('comparisonKey', () => {
  it('gives a pair of files one key whichever of the two it is reported in', () => {
    expect(pairKey('src/b.ts', 'pair:src/b.ts|src/a.ts:block')).toBe(
      pairKey('src/a.ts', 'pair:src/a.ts|src/b.ts:block'),
    );
    expect(pairKey('src/a.ts', 'pair:src/b.ts|src/a.ts:block')).toBe(
      pairKey('src/a.ts', 'pair:src/a.ts|src/b.ts:block'),
    );
  });
});

describe('packageMoves', () => {
  it('moves no package when a renamed file sits outside any package', () => {
    expect(packageMoves('First.java', 'Second.java')).toEqual(new Map());
  });
});
