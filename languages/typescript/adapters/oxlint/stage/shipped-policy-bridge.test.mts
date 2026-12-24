import { mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fieldOf, fieldsOf, listOf } from '../../../../../shared/values/readers.mts';
import { regexpPlugin } from '../../../preset/eslint-config/regexp/regexp-plugin.mts';
import { browserTestPlugins } from '../../../preset/eslint-config/test-honesty/browser-tests/browser-test-rules.mts';
import { nitpickerRules } from '../../../preset/eslint-plugin/index.mts';
import {
  nitpickerRules as policyNitpickerRules,
  policyPlugin,
} from '../../../preset/eslint-config/registry/policy-plugins.mts';
import { ENGINE_PLUGIN_RULES } from '../../../preset/eslint-plugin/engine/engine-rules.mts';
import type { Translation } from '../plan/oxlint-shapes.mts';
import { bridgedPlugin } from '../oxlint-bridge.mts';
import { STAGE_DIRECTORY, writeStageConfigs } from './oxlint-stage.mts';

const PACKAGE_ROOT = fileURLToPath(new URL('../../../../../', import.meta.url));
const SHIPPED_POLICIES = [
  'languages/typescript/preset/defaults/eslint.config.mts',
  ...['coding-standards', 'errors', 'logging', 'module-effects'].map(
    (name) => `languages/typescript/preset/eslint-config/policies/${name}.config.mts`,
  ),
];
const DIRECT_PLUGINS: ReadonlyMap<string, unknown> = new Map<string, unknown>([
  ['nitpicker', policyNitpickerRules],
  ['regexp', regexpPlugin],
  ['cypress', browserTestPlugins.cypress],
  ['playwright', browserTestPlugins.playwright],
  ['vitest', policyPlugin('@vitest/eslint-plugin')],
]);
const stage = mkdtempSync(path.join(tmpdir(), 'nitpicker-shipped-bridge-'));
mkdirSync(path.join(stage, STAGE_DIRECTORY));

afterAll(() => {
  rmSync(stage, { recursive: true, force: true });
});

async function pluginsOf(policy: string): Promise<[string, unknown][]> {
  const loaded: unknown = await import(path.join(PACKAGE_ROOT, policy));
  return listOf(fieldOf(loaded, 'default')).flatMap((entry) =>
    Object.entries(fieldsOf(fieldOf(entry, 'plugins'))),
  );
}

describe('plugins the bridge loads without the lint policy', () => {
  beforeEach(() => {
    vi.stubEnv(
      'NITPICKER_DIFF_ESLINT_POLICY_CONFIG',
      path.join(PACKAGE_ROOT, SHIPPED_POLICIES[0] ?? ''),
    );
    vi.stubEnv('NITPICKER_DIFF_ESLINT_PROJECT_LAYER', '');
    vi.stubEnv('NITPICKER_DIFF_ESLINT_EXTRA_POLICY_CONFIG', '');
  });

  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it.each(
    SHIPPED_POLICIES.map((policy, index) => [
      policy,
      index === 0 ? ['cypress', 'nitpicker', 'playwright', 'regexp', 'vitest'] : ['nitpicker'],
    ]),
  )('are the plugin objects %s lints with', async (policy, namespaces) => {
    const bound = (await pluginsOf(policy)).filter(([namespace]) => DIRECT_PLUGINS.has(namespace));

    expect([...new Set(bound.map(([namespace]) => namespace))].sort()).toEqual(namespaces);
    expect(bound.filter(([namespace, plugin]) => DIRECT_PLUGINS.get(namespace) !== plugin)).toEqual(
      [],
    );
  });

  it('hands over only the requested nitpicker rules, the same modules the plugin holds', async () => {
    const names = Object.keys(nitpickerRules.rules).slice(0, 12);
    const bridged = fieldsOf(
      (await bridgedPlugin({ namespace: 'nitpicker', alias: 'n', ruleNames: names })).rules,
    );

    expect(Object.keys(bridged)).toEqual(names);
    const plain = names.filter((name) => !ENGINE_PLUGIN_RULES.has(name));
    expect(plain.filter((name) => bridged[name] !== nitpickerRules.rules[name])).toEqual([]);
  });

  it('imports the policy for a copy of the shipped policy kept elsewhere in the package', async () => {
    vi.stubEnv(
      'NITPICKER_DIFF_ESLINT_POLICY_CONFIG',
      path.join(PACKAGE_ROOT, 'nested-checkout', SHIPPED_POLICIES[0] ?? ''),
    );
    vi.stubEnv('NITPICKER_DIFF_ESLINT_PROJECT_ROOT', '');

    await expect(
      bridgedPlugin({ namespace: 'nitpicker', alias: 'n', ruleNames: [] }),
    ).rejects.toThrow('NITPICKER_DIFF_ESLINT_PROJECT_ROOT is required');
  });

  it('imports the policy when a project layer is set', async () => {
    vi.stubEnv('NITPICKER_DIFF_ESLINT_PROJECT_LAYER', '{"config":"eslint.config.mjs"}');
    vi.stubEnv('NITPICKER_DIFF_ESLINT_PROJECT_ROOT', '');

    await expect(bridgedPlugin({ namespace: 'regexp', alias: 'r', ruleNames: [] })).rejects.toThrow(
      'NITPICKER_DIFF_ESLINT_PROJECT_ROOT is required',
    );
  });

  it('hands over the rules when the layer variables are not set at all', async () => {
    vi.stubEnv('NITPICKER_DIFF_ESLINT_PROJECT_LAYER', undefined);
    vi.stubEnv('NITPICKER_DIFF_ESLINT_EXTRA_POLICY_CONFIG', undefined);

    const bridged = await bridgedPlugin({ namespace: 'regexp', alias: 'r', ruleNames: [] });

    expect(bridged.rules).toBe(regexpPlugin.rules);
  });

  it('hands over the regexp plugin rules as the policy has them', async () => {
    const bridged = await bridgedPlugin({ namespace: 'regexp', alias: 'r', ruleNames: [] });

    expect(bridged.rules).toBe(regexpPlugin.rules);
  });

  it.each([...DIRECT_PLUGINS].filter(([namespace]) => namespace !== 'nitpicker'))(
    'hands over the %s rules the policy lints with',
    async (namespace, plugin) => {
      const bridged = await bridgedPlugin({ namespace, alias: 'p', ruleNames: [] });

      expect(bridged.rules).toBe(fieldOf(plugin, 'rules'));
    },
  );
});

describe('JavaScript plugins in the stage configs', () => {
  function configFor(rule: string) {
    const translation: Translation = {
      partitions: [
        {
          settings: {},
          files: ['a.ts'],
          overrides: [{ files: ['a.ts'], globals: {}, rules: { [rule]: 'error' } }],
        },
      ],
      residual: [],
      ruleNames: new Map(),
      replayed: new Map(),
      plugins: [
        { namespace: 'used', alias: 'js-used', ruleNames: ['rule'] },
        { namespace: 'idle', alias: 'js-idle', ruleNames: ['rule'] },
      ],
      typeAwareRules: new Set(),
    };
    const [config] = writeStageConfigs({ stage, translation });
    const text = readFileSync(config?.configPath ?? '', 'utf8');
    return {
      plugins: listOf(fieldOf(JSON.parse(text), 'jsPlugins')),
      loadsPlugins: config?.loadsPlugins,
    };
  }

  it('are listed only in a pass that turns on one of their rules', () => {
    expect(configFor('js-used/rule')).toEqual({
      plugins: ['./.nitpicker-oxlint/js-used.mjs'],
      loadsPlugins: true,
    });
  });

  it('are not loaded by a pass with only built-in rules', () => {
    expect(configFor('no-debugger')).toEqual({ plugins: [], loadsPlugins: false });
  });
});
