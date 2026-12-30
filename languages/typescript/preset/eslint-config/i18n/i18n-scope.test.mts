import { ESLint, type Linter } from 'eslint';
import formatjs from 'eslint-plugin-formatjs';
import { existsSync, readdirSync } from 'node:fs';
import path from 'node:path';
import tseslint from 'typescript-eslint';
import { describe, expect, it } from 'vitest';
import { POLICY_FILES } from '../../checks/policy-files.mts';
import { strictEslintRuleIds } from '../policy/strict-rule-ids.mts';
import { isTypescriptStrictRule } from '../../strict-rules.mts';
import { fieldOf, fieldsOf, listOf } from '../../../../../shared/values/readers.mts';
import { resolveHeadPolicy } from '../../head-policy.mts';
import { i18nRuleIds, i18nRuleNames, i18nRules } from './i18n-rules.mts';
import { policyPart } from '../../test-support/policy-part.mts';
import { usePresetConfig } from '../../test-support/preset-config-import.mts';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';

const i18nOffRules = [
  'blocklist-elements',
  'enforce-id',
  'enforce-message-types',
  'enforce-plural-rules',
  'no-camel-case',
  'no-emoji',
  'no-id',
  'no-literal-string-in-object',
  'prefer-formatted-message',
];

const { linterConfigFor } = usePresetConfig('i18n');
const { emptyProject, projectWith: projectWithFiles } =
  useTemporaryProjects('nitpicker-i18n-scope-');

function projectWith(manifest: string | undefined) {
  return manifest === undefined ? emptyProject() : projectWithFiles({ 'package.json': manifest });
}

const INTL = { dependencies: { 'react-intl': '7.0.0' } };

type Project = Parameters<typeof policyPart>[1];

async function hasI18nRules(project: Project): Promise<boolean> {
  const entries = await policyPart(['i18n'], project);
  return entries.some(({ plugins }) => plugins?.['formatjs'] !== undefined);
}

async function i18nEntry(policy: object = {}) {
  const entries = await policyPart(['i18n'], { manifest: INTL, policy });
  return entries.find(({ plugins }) => plugins?.['formatjs'] !== undefined);
}

function manifestWith(fields: object) {
  return JSON.stringify({ name: 'app', ...fields });
}

describe('i18n detection', () => {
  it.each([
    ['react-intl in dependencies', { dependencies: { 'react-intl': '7.0.0' } }],
    ['react-intl in devDependencies', { devDependencies: { 'react-intl': '7.0.0' } }],
    ['@formatjs/intl in dependencies', { dependencies: { '@formatjs/intl': '3.0.0' } }],
    ['@formatjs/intl in devDependencies', { devDependencies: { '@formatjs/intl': '3.0.0' } }],
    ['react-intl as a peer dependency of a library', { peerDependencies: { 'react-intl': '7' } }],
  ])('turns on with %s', async (_name, manifest) => {
    expect(await hasI18nRules({ manifest })).toBe(true);
  });

  it.each([
    ['a manifest without dependencies', {}],
    ['react without an i18n library', { dependencies: { react: '19.0.0' } }],
    ['another i18n library', { dependencies: { i18next: '25.0.0' } }],
    [
      'react-intl only as an optional peer dependency',
      {
        peerDependencies: { 'react-intl': '7' },
        peerDependenciesMeta: { 'react-intl': { optional: true } },
      },
    ],
    ['a similarly named package', { dependencies: { 'react-intl-extra': '1.0.0' } }],
  ])('stays off with %s', async (_name, manifest) => {
    expect(await hasI18nRules({ manifest })).toBe(false);
  });

  it.each([
    ['no manifest', undefined],
    ['a malformed manifest', '{ not json'],
  ])('stays off with %s', async (_name, manifest) => {
    const config = await linterConfigFor({ root: projectWith(manifest) });
    expect(config.some(({ plugins }) => plugins?.['formatjs'] !== undefined)).toBe(false);
  });

  it('stays off for the JavaScript preset whatever package.json or the config says', async () => {
    const policy = { preset: 'javascript' };

    expect(await hasI18nRules({ manifest: INTL, policy })).toBe(false);
    expect(
      await hasI18nRules({ manifest: INTL, policy: { ...policy, i18n: { enabled: true } } }),
    ).toBe(false);
  });

  it('lets the config switch the scope on or off whatever package.json says', async () => {
    expect(await hasI18nRules({ manifest: INTL, policy: { i18n: { enabled: false } } })).toBe(
      false,
    );
    expect(await hasI18nRules({ policy: { i18n: { enabled: true } } })).toBe(true);
    expect(await hasI18nRules({ manifest: INTL, policy: { i18n: {} } })).toBe(true);
    expect(await hasI18nRules({ policy: { i18n: {} } })).toBe(false);
  });
});

describe('the scope decision in the head policy', () => {
  it('is made once from the head checkout, whichever tree a run lints', () => {
    const withIntl = projectWith(manifestWith({ dependencies: { 'react-intl': '7.0.0' } }));
    const without = projectWith(manifestWith({ dependencies: { react: '19.0.0' } }));

    const [intl, react] = [resolveHeadPolicy({}, withIntl), resolveHeadPolicy({}, without)];

    expect([intl.i18n, intl.react]).toEqual([{ enabled: true }, { enabled: false }]);
    expect([react.i18n, react.react]).toEqual([
      { enabled: false },
      { enabled: true, major: 19, styling: 'class-names', autoCleanup: true },
    ]);
  });

  it('keeps what the config sets, and the other settings of the key', () => {
    const withIntl = projectWith(manifestWith({ dependencies: { 'react-intl': '7.0.0' } }));
    const policy = resolveHeadPolicy(
      { i18n: { enabled: false, functionNames: ['translate'] }, react: { styling: 'css-in-js' } },
      withIntl,
    );

    expect(policy.i18n).toEqual({ enabled: false, functionNames: ['translate'] });
    expect(policy.react).toEqual({ styling: 'css-in-js', enabled: false });
  });

  it('leaves the policy alone without a project root or for another preset', () => {
    const withIntl = projectWith(manifestWith({ dependencies: { 'react-intl': '7.0.0' } }));

    expect(resolveHeadPolicy({})).not.toHaveProperty('i18n');
    expect(resolveHeadPolicy({ preset: 'python' }, withIntl)).not.toHaveProperty('i18n');
  });
});

function settingOf(name: string): unknown {
  return fieldOf(fieldOf(i18nRules, name), 'setting');
}

describe('the rule decisions', () => {
  it('classifies every rule of the installed plugin as on or off, once', () => {
    const classified = [...i18nRuleNames, ...i18nOffRules];

    expect(classified.toSorted()).toEqual(Object.keys(formatjs.rules ?? {}).toSorted());
    expect(new Set(classified).size).toBe(classified.length);
  });

  it('writes the literal form for the default message and the description', () => {
    expect(settingOf('enforce-default-message')).toEqual(['error', 'literal']);
    expect(settingOf('enforce-description')).toEqual(['error', 'literal']);
  });

  it('holds every enabled rule to the strict gate without listing it among the always-on rules', () => {
    expect(i18nRuleIds.filter((id) => id === 'formatjs/no-offset')).toEqual(['formatjs/no-offset']);
    expect(i18nOffRules.filter((id) => id === 'no-emoji')).toEqual(['no-emoji']);
    expect(i18nRuleIds.filter((id) => !isTypescriptStrictRule(id))).toEqual([]);
    expect(i18nRuleIds.filter((id) => strictEslintRuleIds.includes(id))).toEqual([]);
    expect(i18nOffRules.filter((name) => isTypescriptStrictRule(`formatjs/${name}`))).toEqual([]);
  });

  it('runs every rule as an error', () => {
    const names = Object.keys(i18nRules);
    expect(names.filter((name) => name === 'no-offset')).toEqual(['no-offset']);
    expect(names.map((name) => [name, [settingOf(name)].flat()[0]])).toEqual(
      names.map((name) => [name, 'error']),
    );
  });
});

async function calculatedConfig(
  entries: readonly Linter.Config[],
  file: string,
): Promise<Readonly<Record<string, unknown>>> {
  const eslint = new ESLint({
    cwd: path.resolve(import.meta.dirname, '../../defaults'),
    overrideConfigFile: true,
    overrideConfig: [{ languageOptions: { parser: tseslint.parser } }, ...entries],
  });
  return fieldsOf(fieldOf(await eslint.calculateConfigForFile(file), 'rules'));
}

describe('the i18n scope config', () => {
  it('configures exactly the listed rule ids and implements each one', async () => {
    const entry = await i18nEntry();

    expect(Object.keys(entry?.rules ?? {}).toSorted()).toEqual(i18nRuleIds.toSorted());
    expect(
      Object.keys(fieldsOf(fieldOf(entry?.plugins?.['formatjs'], 'rules'))).toSorted(),
    ).toEqual(i18nRuleNames.toSorted());
  });

  it('applies to production source only, not to tests', async () => {
    const entries = await policyPart(['i18n'], { manifest: INTL });

    const production = ['src/ui/panel.tsx', 'src/ui/messages.ts'];
    const tests = ['src/ui/panel.test.tsx', 'test/panel.tsx', 'src/ui/__tests__/panel.tsx'];
    const productionConfigs = await Promise.all(
      production.map((file) => calculatedConfig(entries, file)),
    );
    const testConfigs = await Promise.all(tests.map((file) => calculatedConfig(entries, file)));
    expect(
      productionConfigs.map((config) => config['formatjs/enforce-description'] !== undefined),
    ).toEqual(production.map(() => true));
    expect(testConfigs.map((config) => config['formatjs/enforce-description'])).toEqual(
      tests.map(() => undefined),
    );
  });

  it('skips story files, which hold literal arguments on purpose', async () => {
    const entries = await policyPart(['i18n'], { manifest: INTL });

    const files = ['src/ui/panel.stories.tsx', 'src/ui/panel.story.jsx'];
    const configs = await Promise.all(files.map((file) => calculatedConfig(entries, file)));
    expect(configs.map((config) => config['formatjs/enforce-description'])).toEqual(
      files.map(() => undefined),
    );
  });

  it('hands the wrapper names to the plugin as settings, and nothing when unset', async () => {
    const plain = await i18nEntry();
    const named = await i18nEntry({
      i18n: { functionNames: ['translate'], componentNames: ['Text'] },
    });

    expect(plain?.settings).toEqual({ formatjs: {} });
    expect(named?.settings).toEqual({
      formatjs: { additionalFunctionNames: ['translate'], additionalComponentNames: ['Text'] },
    });
  });

  it('hashes the scope files it runs', () => {
    const folder = path.join(import.meta.dirname);
    const sources = readdirSync(folder)
      .filter((name) => name.endsWith('.mts') && !name.endsWith('.test.mts'))
      .map(
        (name) =>
          `languages/typescript/preset/eslint-config/i18n/${name.replace(/\.mts$/u, '.mjs')}`,
      );
    const repositoryRoot = path.resolve(import.meta.dirname, '../../../../..');

    const files = [...sources, 'languages/typescript/preset/eslint-config/scope-support.mjs'];
    expect(sources).toHaveLength(4);
    expect(files.filter((file) => !POLICY_FILES.includes(file))).toEqual([]);
    expect(
      files.filter(
        (file) => !existsSync(path.join(repositoryRoot, file.replace(/\.mjs$/u, '.mts'))),
      ),
    ).toEqual([]);
  });

  it('follows a custom layout', async () => {
    const entries = await policyPart(['i18n'], {
      manifest: INTL,
      policy: { layout: { sourceRoots: ['lib'] } },
    });

    expect(await calculatedConfig(entries, 'lib/panel.tsx')).toHaveProperty(
      'formatjs/enforce-description',
    );
    expect(await calculatedConfig(entries, 'src/panel.tsx')).not.toHaveProperty(
      'formatjs/enforce-description',
    );
  });
});

async function presetConfigFor({ manifest, policy }: { manifest: object; policy?: object }) {
  return linterConfigFor({ root: projectWith(JSON.stringify(manifest)), policy });
}

function ruleIdsOf(config: readonly Linter.Config[]) {
  return new Set(config.flatMap((entry) => Object.keys(entry.rules ?? {})));
}

describe('the preset config', () => {
  it('has no i18n rule or plugin in a project without react-intl', async () => {
    const config = await presetConfigFor({ manifest: { dependencies: { react: '19.0.0' } } });

    expect([...ruleIdsOf(config)].filter((id) => id.startsWith('formatjs/'))).toEqual([]);
    expect(config.some((entry) => entry.plugins?.['formatjs'] !== undefined)).toBe(false);
  });

  it('turns the i18n scope on when package.json lists react-intl', async () => {
    const config = await presetConfigFor({ manifest: INTL });

    expect(i18nRuleIds.filter((id) => id === 'formatjs/no-offset')).toEqual(['formatjs/no-offset']);
    expect(i18nRuleIds.filter((id) => !ruleIdsOf(config).has(id))).toEqual([]);
  });

  it('follows the config override over package.json in both directions', async () => {
    const off = await presetConfigFor({
      manifest: INTL,
      policy: { i18n: { enabled: false } },
    });
    const on = await presetConfigFor({ manifest: {}, policy: { i18n: { enabled: true } } });

    expect(ruleIdsOf(off).has('formatjs/enforce-description')).toBe(false);
    expect(ruleIdsOf(on).has('formatjs/enforce-description')).toBe(true);
  });

  it('keeps the i18n scope independent of the React scope', async () => {
    const config = await presetConfigFor({ manifest: INTL });

    expect(ruleIdsOf(config).has('react-hooks/rules-of-hooks')).toBe(false);
    expect(ruleIdsOf(config).has('formatjs/enforce-description')).toBe(true);
  });

  it('lifts an i18n rule only for the configured paths', async () => {
    const config = await presetConfigFor({
      manifest: INTL,
      policy: {
        exceptions: [
          {
            rule: 'formatjs/no-literal-string-in-jsx',
            paths: ['src/legacy/**'],
            reason: 'Screens not translated yet',
          },
        ],
      },
    });
    const eslint = new ESLint({
      cwd: path.resolve(import.meta.dirname, '../../defaults'),
      overrideConfigFile: true,
      overrideConfig: config,
    });

    const legacy = fieldOf(
      fieldOf(await eslint.calculateConfigForFile('src/legacy/panel.tsx'), 'rules'),
      'formatjs/no-literal-string-in-jsx',
    );
    const fresh = fieldOf(
      fieldOf(await eslint.calculateConfigForFile('src/fresh/panel.tsx'), 'rules'),
      'formatjs/no-literal-string-in-jsx',
    );

    expect(listOf(legacy)[0]).toBe(0);
    expect(listOf(fresh)[0]).toBe(2);
  });

  it('skips an exception that names an i18n rule when the scope is off', async () => {
    const config = await presetConfigFor({
      manifest: {},
      policy: {
        exceptions: [
          { rule: 'formatjs/enforce-description', paths: ['src/**'], reason: 'Not translated' },
        ],
      },
    });

    expect(ruleIdsOf(config).has('formatjs/enforce-description')).toBe(false);
  });

  it.each(['formatjs/enforce-descripton', 'formatjs/no-emoji'])(
    'still rejects an exception that names the unknown or switched-off i18n rule %s',
    async (rule) => {
      await expect(
        presetConfigFor({
          manifest: INTL,
          policy: { exceptions: [{ rule, paths: ['src/**'], reason: 'Typo' }] },
        }),
      ).rejects.toThrow(`unknown rules: ${rule}`);
    },
  );
});
