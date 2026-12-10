import { describe, expect, it } from 'vitest';
import { translatePlan } from '../../oxlint-translation.mts';
import type { OxlintPlan } from '../../plan/oxlint-shapes.mts';
import { type NodeReplay, withNodeReplay } from './node-replay.mts';

const PLAIN = 'nitpicker/no-silent-catch';
const TYPED = 'nitpicker/no-mutating-method-in-domain';
const OTHER = 'react-x/no-leaked-render';

function replayOf(overrides: Partial<NodeReplay> = {}): NodeReplay {
  return {
    rows: new Map(),
    plainFiles: new Set(['a.ts', 'b.ts']),
    typedFiles: new Set(['a.ts']),
    plainRules: new Set([PLAIN, OTHER]),
    typedRules: new Set([TYPED]),
    conditionsHold: () => true,
    ...overrides,
  };
}

function planOf(
  rules: Readonly<Record<string, unknown>>,
  typedPluginRules: string[] = [],
): OxlintPlan {
  return {
    groups: [{ files: ['a.ts', 'b.ts', 'c.ts'], rules }],
    noInlineConfig: [],
    typedPluginRules,
    ruleMessages: {},
    nativeRules: [],
  };
}

describe('rules Node replays', () => {
  it('are the own engine rules, on the files the engine answered for them', () => {
    const { groups } = withNodeReplay(planOf({ [PLAIN]: 'error', [OTHER]: 'error' }), replayOf());

    expect(groups).toEqual([
      {
        files: ['a.ts', 'b.ts'],
        rules: { [PLAIN]: 'error', [OTHER]: 'error' },
        replayRules: [PLAIN],
      },
      { files: ['c.ts'], rules: { [PLAIN]: 'error', [OTHER]: 'error' } },
    ]);
  });

  it('need typed answers for a typed rule', () => {
    const { groups } = withNodeReplay(planOf({ [PLAIN]: 'error', [TYPED]: 'error' }), replayOf());

    expect(groups.map(({ files, replayRules }) => [files, replayRules])).toEqual([
      [['a.ts'], [PLAIN, TYPED]],
      [['b.ts', 'c.ts'], undefined],
    ]);
  });

  it('leave rules that still need a program to ESLint', () => {
    const plan = planOf({ [TYPED]: 'error' }, [TYPED]);

    expect(withNodeReplay(plan, replayOf()).groups).toEqual(plan.groups);
  });

  it('leave the plan alone when the engine did not run', () => {
    const plan = planOf({ [PLAIN]: 'error' });

    expect(withNodeReplay(plan, undefined)).toBe(plan);
  });

  it('are not staged for oxlint, but keep their names for directive comments', () => {
    const plan = withNodeReplay(planOf({ [PLAIN]: 'error' }), replayOf());
    const translation = translatePlan(plan, { nativeRules: new Map(), bridgedRules: new Set() });

    expect(translation.partitions[0]?.overrides.map(({ rules }) => rules)).toEqual([
      {},
      { 'js-nitpicker/no-silent-catch': 'error' },
    ]);
    expect(translation.ruleNames.get('js-nitpicker/no-silent-catch')).toBe(PLAIN);
    expect([...translation.replayed]).toEqual([
      ['a.ts', [PLAIN]],
      ['b.ts', [PLAIN]],
    ]);
  });
});
