import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { EngineFinding } from '../../../../../../shared/engine/engine-rows.mts';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { engineReplay } from '../engine-pass.mts';
import type { LintResult, OxlintPlan } from '../../plan/oxlint-shapes.mts';
import {
  answersFor,
  filesToNarrow,
  NARROWED_KEYS_RULE,
  withNarrowedKeys,
  withoutNarrowedKeys,
} from './narrowed-keys.mts';

const DEPRECATED = '@typescript-eslint/no-deprecated';
const projectWith = useTempProjects('nitpicker-narrowed-keys-');

function row(rule: string, line: number, column: number): EngineFinding {
  return { file: 'src/a.ts', rule: `nitpicker/${rule}`, line, column, message: 'text' };
}

function linted(filePath: string, places: readonly [string, number, number][]): LintResult {
  const messages = places.map(([ruleId, line, column]) => ({
    ruleId,
    line,
    column,
    message: 'text',
    severity: 2,
  }));
  return { filePath, messages };
}

function planWith(rules: OxlintPlan['groups'][number]['rules']): OxlintPlan {
  return {
    groups: [{ files: ['src/a.ts'], rules }],
    noInlineConfig: [],
    typedPluginRules: [],
    ruleMessages: {},
    nativeRules: [],
  };
}

function environmentWith(typedLinter: string) {
  const root = projectWith({
    'policy.json': JSON.stringify({ tools: { eslint: { typedLinter } } }),
  });
  return { [HEAD_POLICY_ENV]: path.join(root, 'policy.json') };
}

describe('the deprecated keys of other union members', () => {
  it('are told apart from the findings of the other rules', () => {
    const key = row(NARROWED_KEYS_RULE, 3, 5);
    const finding = row('no-silent-catch', 3, 5);

    expect(withNarrowedKeys([finding, key])).toEqual({ findings: [finding], narrowedKeys: [key] });
  });

  it('lose the deprecation reported at their place and nothing else', () => {
    const results = [
      linted('src/a.ts', [
        [DEPRECATED, 3, 5],
        [DEPRECATED, 3, 6],
        [DEPRECATED, 4, 5],
        ['no-var', 3, 5],
      ]),
      linted('src/b.ts', [[DEPRECATED, 3, 5]]),
    ];

    expect(withoutNarrowedKeys(results, [row(NARROWED_KEYS_RULE, 3, 5)])).toEqual([
      linted('src/a.ts', [
        [DEPRECATED, 3, 6],
        [DEPRECATED, 4, 5],
        ['no-var', 3, 5],
      ]),
      linted('src/b.ts', [[DEPRECATED, 3, 5]]),
    ]);
  });

  it('are not asked for in a pass that oxlint does not follow', async () => {
    const root = projectWith({ 'tsconfig.json': '{}' });

    const engine = await engineReplay({
      plan: planWith({ [DEPRECATED]: 'error' }),
      projectRoot: root,
      projectConfigPath: path.join(root, 'tsconfig.json'),
      environment: {},
      timeoutMs: undefined,
      directory: root,
    });

    expect([engine.narrowedKeys, engine.unfilteredKeys]).toEqual([[], false]);
  });

  it('are answered for when the engine had the types of every file', () => {
    const asked = new Set(['src/a.ts']);
    const without = { ...row('no-silent-catch', 1, 1), rule: '!types' };

    expect(answersFor(asked, [row(NARROWED_KEYS_RULE, 3, 5)])).toBe(true);
    expect(answersFor(asked, [{ ...without, file: 'src/b.ts' }])).toBe(true);
    expect(answersFor(asked, [without])).toBe(false);
    expect(answersFor(new Set(), [])).toBe(false);
  });

  it('are asked for only when the linter that reports them runs the rule', () => {
    const plan = planWith({ [DEPRECATED]: 'error' });

    expect(filesToNarrow(plan, environmentWith('tsgolint'))).toEqual(new Set());
    expect(filesToNarrow(planWith({ 'no-var': 'error' }), environmentWith('tsrs'))).toEqual(
      new Set(),
    );
  });

  it.skipIf(process.platform === 'win32')('are asked for with the linter inside tsrs', () => {
    const plan = planWith({ [DEPRECATED]: 'error' });

    expect(filesToNarrow(plan, environmentWith('tsrs'))).toEqual(new Set(['src/a.ts']));
  });
});
