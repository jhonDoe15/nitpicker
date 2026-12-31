import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { EngineFinding } from '../../../../../../shared/engine/engine-rows.mts';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { parseJson } from '../../../../../../shared/values/readers.mts';
import type { OxlintPlan, PlanGroup } from '../../plan/oxlint-shapes.mts';
import { nodeReplay, withNodeReplay } from '../replay/node-replay.mts';
import { typeAwareAnswers, withoutTypeAwareRows } from './type-aware-answers.mts';
import { typeAwareRulesOf } from './type-aware-rules.mts';

const FLOATING = '@typescript-eslint/no-floating-promises';
const RETURNS = '@typescript-eslint/return-await';
const FLOATING_OPTIONS = {
  allowForKnownSafeCalls: [],
  allowForKnownSafePromises: [],
  checkThenables: false,
  ignoreIIFE: false,
};
const projectWith = useTempProjects('nitpicker-type-aware-');

function planOf(groups: readonly PlanGroup[]): OxlintPlan {
  return {
    groups,
    noInlineConfig: [],
    typedPluginRules: [FLOATING, RETURNS],
    ruleMessages: {},
    nativeRules: [
      { scope: 'typescript', value: 'no-floating-promises', type_aware: true },
      { scope: 'typescript', value: 'return-await', type_aware: true },
      { scope: 'eslint', value: 'no-debugger', type_aware: false },
    ],
  };
}

function rulesOf(plan: OxlintPlan, typedLinter = 'tsrs') {
  const root = projectWith({
    'policy.json': JSON.stringify({ tools: { eslint: { typedLinter } } }),
  });
  const environment = { ...process.env, [HEAD_POLICY_ENV]: path.join(root, 'policy.json') };
  return typeAwareRulesOf({ plan, directory: root, environment, timeoutMs: undefined });
}

const files = ['src/a.ts'];

describe.skipIf(process.platform === 'win32')(
  'the type-aware rules the engine is asked for',
  () => {
    it('carry the options oxlint gives its linter, defaults filled in', async () => {
      const plain = { files, rules: { [FLOATING]: 'error', 'no-debugger': 'error' } };
      const configured = {
        files: ['src/b.ts', 'src/c.ts'],
        rules: { [FLOATING]: ['error', { ignoreVoid: false }], [RETURNS]: ['error', 'always'] },
      };
      const untyped = { files: ['src/d.ts'], rules: { 'no-debugger': 'error' } };
      const asked = await rulesOf(planOf([plain, configured, untyped]));

      const settings = [plain, configured].map((group) =>
        parseJson(String(asked.settings.get(group)).replace('type-aware=', '')),
      );
      expect(settings).toEqual([
        [{ name: 'no-floating-promises', options: { ...FLOATING_OPTIONS, ignoreVoid: true } }],
        [
          { name: 'no-floating-promises', options: { ...FLOATING_OPTIONS, ignoreVoid: false } },
          { name: 'return-await', options: 'always' },
        ],
      ]);
      expect([asked.ids, asked.files, asked.settings.size]).toEqual([
        new Set([FLOATING, RETURNS]),
        new Set(['src/a.ts', 'src/b.ts', 'src/c.ts']),
        2,
      ]);
    });

    it.each([
      ['oxlint refuses an option', ['error', { ignoreVoyd: false }], 'tsrs'],
      ['another linter runs the type-aware pass', 'error', 'tsgolint'],
    ])('are none when %s', async (_reason, setting, typedLinter) => {
      const asked = await rulesOf(planOf([{ files, rules: { [FLOATING]: setting } }]), typedLinter);

      expect([asked.ids.size, asked.files.size, asked.settings.size]).toEqual([0, 0, 0]);
    });
  },
);

describe('the answers to the type-aware rules', () => {
  const PLAIN = 'nitpicker/no-silent-catch';
  const place = { line: 1, column: 1, message: 'text' };
  const rows: EngineFinding[] = [
    { ...place, file: 'a.ts', rule: FLOATING },
    { ...place, file: 'a.ts', rule: PLAIN },
    { ...place, file: 'b.ts', rule: '_HandBack', message: `${FLOATING},regexp/no-empty-group` },
    { ...place, file: 'c.ts', rule: '!types' },
  ];
  const names = ['a.ts', 'b.ts', 'c.ts'];
  const typeAware = {
    ids: new Set([FLOATING]),
    files: new Set(names),
    settings: new Map<PlanGroup, string>(),
  };

  it('stay out of the rows that ESLint and the plugin host replay', () => {
    expect(withoutTypeAwareRows(rows, typeAware)).toEqual([
      rows[1],
      { ...rows[2], message: 'regexp/no-empty-group' },
      rows[3],
    ]);
  });

  it('leave a file without types and a rule handed back to the type-aware pass', () => {
    const answers = typeAwareAnswers(
      { environment: process.env },
      { typeAware, unfilteredKeys: false },
      rows,
    );
    const sections = { file: names, ownFile: names, rule: [], typedFile: [], typedRule: [] };
    const replay = nodeReplay({ findings: [], sections, typeAware: answers }, () => true);
    const plan = planOf([{ files: names, rules: { [FLOATING]: 'error' } }]);

    expect(
      withNodeReplay(plan, replay).groups.map((group) => [group.files, group.replayRules]),
    ).toEqual([
      [['a.ts'], [FLOATING]],
      [['b.ts', 'c.ts'], undefined],
    ]);
    expect(replay.rows.get('a.ts')).toEqual([rows[0]]);
  });

  it('count for nothing when the keys of other union members were not filtered', () => {
    const asked = { typeAware, unfilteredKeys: true };

    expect(typeAwareAnswers({ environment: {} }, asked, rows)).toBeUndefined();
  });
});
