import { rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { withEngineNotices } from '../../../../../../shared/engine/notices/notice-scope.mts';
import type { OxlintPlan } from '../../plan/oxlint-shapes.mts';
import { createProject, lintProject, TYPED_POLICY } from '../../test-support/oxlint-project.mts';
import { missingBaseOf, planWithoutTypes, withoutTypedRules } from './missing-base.mts';

const roots: string[] = [];

function configOf(files: Readonly<Record<string, string>>): string {
  const root = createProject('nitpicker-missing-base-test-', files);
  roots.push(root);
  return path.join(root, 'tsconfig.json');
}

const PLAN: OxlintPlan = {
  groups: [
    {
      files: ['src/a.ts'],
      rules: {
        curly: 'error',
        '@typescript-eslint/no-floating-promises': 'error',
        'nitpicker/typed-own-rule': 'error',
      },
      globals: {},
      settings: {},
    },
  ],
  noInlineConfig: [],
  typedPluginRules: ['nitpicker/typed-own-rule'],
  ruleMessages: {},
  nativeRules: [
    { scope: 'eslint', value: 'curly', type_aware: false },
    { scope: 'typescript', value: 'no-floating-promises', type_aware: true },
  ],
};

afterAll(() => {
  for (const root of roots) rmSync(root, { recursive: true, force: true });
});

describe('missingBaseOf', () => {
  it('names a tsconfig further down the extends chain that does not exist', () => {
    const config = configOf({
      'tsconfig.json': '{"extends":"./base.json"}',
      'base.json': '{"extends":"./.svelte-kit/tsconfig.json"}',
    });

    expect(missingBaseOf(config)).toMatch(/\.svelte-kit\/tsconfig\.json$/u);
  });

  it('names a base without an extension, or from a package, from the folder of the config', () => {
    const relative = configOf({ 'tsconfig.json': '{"extends":"./.svelte-kit/tsconfig"}' });
    const packaged = configOf({ 'tsconfig.json': '{"extends":"@tsconfig/svelte/tsconfig.json"}' });

    expect(missingBaseOf(relative)).toBe('./.svelte-kit/tsconfig');
    expect(missingBaseOf(packaged)).toBe('@tsconfig/svelte/tsconfig.json');
  });

  it('finds nothing missing in a chain that is all there, or without a config', () => {
    const config = configOf({ 'tsconfig.json': '{"extends":"./base.json"}', 'base.json': '{}' });

    expect(missingBaseOf(config)).toBeUndefined();
    expect(missingBaseOf(undefined)).toBeUndefined();
  });
});

describe('withoutTypedRules', () => {
  it('keeps only the rules that need no types', () => {
    const plan = withoutTypedRules(PLAN);

    expect(plan.groups.map(({ rules }) => Object.keys(rules))).toEqual([['curly']]);
    expect(plan.typedPluginRules).toEqual([]);
  });
});

describe('planWithoutTypes', () => {
  it('reports the run as incomplete and names the missing tsconfig', async () => {
    const started = {
      settled: Promise.allSettled([Promise.resolve(PLAN)]),
      typedFiles: Promise.resolve(1),
    };

    const { value, failures } = await withEngineNotices(async () => {
      const plan = planWithoutTypes(started, '.nuxt/tsconfig.json');
      const [settled] = await plan.settled;
      return { settled, typedFiles: await plan.typedFiles };
    });

    expect(value.typedFiles).toBeUndefined();
    expect(value.settled).toEqual({ status: 'fulfilled', value: withoutTypedRules(PLAN) });
    expect(failures.map(({ message }) => message)).toEqual([
      "The lint rules that need types did not run: the tsconfig extends '.nuxt/tsconfig.json', which does not " +
        'exist. Generate it (for example with "svelte-kit sync" or "nuxt prepare") and run again.',
    ]);
  });
});

describe('lintWithOxlint without the base of its tsconfig', () => {
  it('lints with the rules that need no types and reports the run as incomplete', async () => {
    const root = path.dirname(
      configOf({
        'tsconfig.json': '{"extends":"./.svelte-kit/tsconfig.json"}',
        'policy.mjs': TYPED_POLICY.replace('rules: {', "rules: { 'no-debugger': 'error',"),
        'src/a.ts': 'debugger;\n',
      }),
    );

    const { value, failures } = await withEngineNotices(() =>
      lintProject({ root, patterns: ['src/**/*.ts'], projectConfigName: 'tsconfig.json' }),
    );

    expect(value.flatMap(({ messages }) => messages.map(({ ruleId }) => ruleId))).toEqual([
      'no-debugger',
    ]);
    expect(failures.map(({ identity }) => identity)).toEqual(['engine-unavailable:lint-types']);
  });
});
