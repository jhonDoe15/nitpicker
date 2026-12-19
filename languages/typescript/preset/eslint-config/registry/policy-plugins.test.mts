import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { type ESLint, Linter, type Rule } from 'eslint';
import jest from 'eslint-plugin-jest';
import { describe, expect, it } from 'vitest';
import { importedFiles } from '../../../../../shared/import-closure.mts';
import {
  nitpickerRules,
  policyPlugin,
  policyRule,
  policySharedConfig,
  preloadPolicyEntries,
  tseslint,
} from './policy-plugins.mts';
import { ruleModulesNamed } from '../../eslint-plugin/plugin-rules.mts';
import { withLazySourceOf } from './lazy-rules.mts';

const REPOSITORY_ROOT = fileURLToPath(new URL('../../../../../', import.meta.url));
const POLICY_ENTRIES = [
  'languages/typescript/preset/defaults/eslint.config.mts',
  'languages/typescript/preset/eslint-config/policies/coding-standards.config.mts',
];
const TYPE_ONLY_STATEMENT = /^\s*(?:import|export)\s+type\b[^;]*;/gmu;
const PACKAGE_IMPORT = /^\s*(?:import|export)\s+(?!type\b)[^;]*?from\s*['"]([^.'"][^'"]*)['"]/gmu;
const PLUGIN_PACKAGE =
  /^(?:typescript-eslint|@typescript-eslint\/.+|(?:@[^/]+\/)?eslint-plugin.*)$/u;
const FIX_GUARD_PACKAGES = new Set(['@typescript-eslint/utils']);
const LAZY_RULE_MAP = /^languages\/typescript\/preset\/eslint-plugin\/registry\/lazy\//u;
const EAGER_PLUGIN =
  /^languages\/typescript\/preset\/eslint-plugin\/(?:index|eager-rules\.generated|registry\/eager\/)/u;

function runtimeClosure(entries: readonly string[]): Map<string, string> {
  const sources = new Map<string, string>();
  const pending = [...entries];
  for (const file of pending) {
    if (!(sources.has(file) || LAZY_RULE_MAP.test(file))) {
      const source = readFileSync(`${REPOSITORY_ROOT}${file}`, 'utf8').replaceAll(
        TYPE_ONLY_STATEMENT,
        '',
      );
      sources.set(file, source);
      pending.push(...importedFiles(file, source, REPOSITORY_ROOT));
    }
  }
  return sources;
}

function lintedWith(plugin: ESLint.Plugin, code: string): string[] {
  const linter = new Linter();
  const messages = linter.verify(
    code,
    [{ plugins: { jest: plugin }, rules: { 'jest/no-focused-tests': 'error' } }],
    { filename: 'a.test.js' },
  );
  return messages.map(
    ({ ruleId, message, line }) => `${String(ruleId)}:${String(line)}:${message}`,
  );
}

describe('the lint policy registry', () => {
  it('lets the shipped policies load without any ESLint plugin package or the eager nitpicker plugin', () => {
    const closure = runtimeClosure(POLICY_ENTRIES);
    const packages = [...closure.values()].flatMap((source) =>
      [...source.matchAll(PACKAGE_IMPORT)].map((match) => match[1] ?? ''),
    );

    expect(
      [...new Set(packages)].filter(
        (name) => PLUGIN_PACKAGE.test(name) && !FIX_GUARD_PACKAGES.has(name),
      ),
    ).toEqual([]);
    expect([...closure.keys()].filter((file) => EAGER_PLUGIN.test(file))).toEqual([]);
  });

  it('gives one plugin object per key, with the meta of the real rules', () => {
    expect(policyPlugin('eslint-plugin-jest')).toBe(policyPlugin('eslint-plugin-jest'));
    expect(policyRule('eslint-plugin-jest', 'no-focused-tests').meta).toEqual(
      jest.rules['no-focused-tests']?.meta,
    );
  });

  it('reports what the real rule reports, loading its module when ESLint first creates it', () => {
    const code = "describe.only('a', () => {});\n";

    expect(lintedWith(policyPlugin('eslint-plugin-jest'), code)).toEqual(lintedWith(jest, code));
    expect(lintedWith(policyPlugin('eslint-plugin-jest'), code)).toHaveLength(1);
  });

  it("holds nitpicker's rules by name with their modules' meta", async () => {
    const [name = ''] = Object.keys(nitpickerRules.rules);
    const modules = await ruleModulesNamed([name]);

    expect(nitpickerRules.rules[name]?.meta).toEqual(Reflect.get(Object(modules[name]), 'meta'));
  });

  it('keeps the shared configurations and parser the policy spreads, pointing at its own objects', () => {
    const [base] = tseslint.configs.strictTypeChecked;

    expect(base?.plugins?.['@typescript-eslint']).toBe(tseslint.plugin);
    expect(base?.languageOptions?.['parser']).toBe(tseslint.parser);
    expect(tseslint.parser.meta?.name).toBe('typescript-eslint/parser');
    expect(typeof tseslint.parser.meta?.version).toBe('string');
    expect(policySharedConfig('@vitest/eslint-plugin/recommended').plugins?.['vitest']).toBe(
      policyPlugin('@vitest/eslint-plugin'),
    );
  });

  it('refuses a plugin, a config or a rule the registry data does not hold', () => {
    expect(() => policyPlugin('eslint-plugin-unknown').rules).toThrow('npm run gen:rules');
    expect(() => Reflect.get(policyPlugin('eslint-plugin-jest'), 'configs')).toThrow(
      'npm run gen:rules',
    );
    expect(() => policyRule('eslint-plugin-jest', 'no-such-rule')).toThrow(
      'has no rule no-such-rule',
    );
    expect(Object.keys({ ...policyPlugin('eslint-plugin-jest') })).toEqual(['meta', 'rules']);
  });

  it('loads the modules of the rules entries enable and of their parser before linting', async () => {
    const entries = [
      {
        plugins: { jest: policyPlugin('eslint-plugin-jest') },
        languageOptions: { parser: tseslint.parser },
        rules: {
          'jest/no-focused-tests': 'error',
          'jest/no-disabled-tests': 'off',
          'no-debugger': 'error',
        },
      },
    ];

    await expect(preloadPolicyEntries(entries)).resolves.toEqual([
      import.meta.resolve('typescript-eslint'),
      import.meta.resolve('eslint-plugin-jest'),
    ]);
    expect(tseslint.parser.parseForESLint('const a = 1;', {}).ast.type).toBe('Program');
  });

  it('preloads a rule that one entry turns on and a later entry turns off', async () => {
    const jestPlugin = policyPlugin('eslint-plugin-jest');
    const loaded = await preloadPolicyEntries([
      { plugins: { jest: jestPlugin }, rules: { 'jest/no-focused-tests': 'error' } },
      { files: ['**/*.config.js'], rules: { 'jest/no-focused-tests': 'off' } },
    ]);

    expect(loaded).toEqual([import.meta.resolve('eslint-plugin-jest')]);
  });

  it('preloads the rule inside a wrapper that takes its source with withLazySourceOf', async () => {
    const inner = policyRule('eslint-plugin-jest', 'no-focused-tests');
    const wrapped = withLazySourceOf(
      { meta: inner.meta, create: (context: Rule.RuleContext) => inner.create(context) },
      () => inner,
    );
    const loaded = await preloadPolicyEntries([
      { plugins: { wrapped: { rules: { only: wrapped } } }, rules: { 'wrapped/only': 'error' } },
    ]);

    expect(loaded).toEqual([import.meta.resolve('eslint-plugin-jest')]);
  });
});
