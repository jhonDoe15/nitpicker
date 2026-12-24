import { describe, expect, it } from 'vitest';
import type { TrackedFinding } from '../model/finding-types.mts';
import { matchAnchoredFindings } from './match.mts';

function anchored(identity: string): TrackedFinding {
  return {
    tool: 'structure',
    rule: 'function-lines-limit',
    path: 'src/a.ts',
    identity,
    message: 'Too long',
    classification: 'enforceable',
    anchor: { key: 'same-body' },
  };
}

describe('matchAnchoredFindings', () => {
  it('pairs findings without a line in the order of their identities', () => {
    const findings = {
      head: [anchored('head:b'), anchored('head:a')],
      base: [anchored('base:b'), anchored('base:a')],
    };

    const pairs = matchAnchoredFindings({
      headFindings: findings.head,
      baseFindings: findings.base,
      snapshots: findings,
      renames: new Map(),
      touchedCode: undefined,
    });

    expect(pairs.map(({ head, base }) => [head.identity, base.identity])).toEqual([
      ['head:a', 'base:a'],
      ['head:b', 'base:b'],
    ]);
  });
});
