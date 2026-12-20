import { readFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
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
  preloadUnlessMetadataOnly,
  tseslint,
} from './policy-plugins.mts';
import { ruleModulesNamed } from '../../eslint-plugin/plugin-rules.mts';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { loadedValue } from './lazy-loading.mts';
import { lazyRule, policyLazyParser, ruleDataOf, withLazySourceOf } from './lazy-rules.mts';

const tree = scratchTrees('nitpicker-lazy-registry-');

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

describe('preloading for the wrapper module', () => {
  const entries = [
    {
      plugins: { jest: policyPlugin('eslint-plugin-jest') },
      rules: { 'jest/no-focused-tests': 'error' },
    },
  ];

  it('loads the rule modules unless the module was imported for its metadata only', async () => {
    const plain = pathToFileURL('/project/wrapper.mjs').href;

    await expect(preloadUnlessMetadataOnly(entries, `${plain}?run=1`)).resolves.toEqual([
      import.meta.resolve('eslint-plugin-jest'),
    ]);
    await expect(preloadUnlessMetadataOnly(entries, `${plain}?metadata-only=`)).resolves.toEqual(
      [],
    );
  });
});

describe('shared configurations of the registry', () => {
  it('refuses a key that holds no configuration and one that is not a single object', () => {
    expect(() => policySharedConfig('eslint-plugin-unknown/recommended')).toThrow(
      'npm run gen:rules',
    );
    expect(() => policySharedConfig('typescript-eslint/strictTypeChecked')).toThrow(
      'The shared configuration typescript-eslint/strictTypeChecked is not one configuration object',
    );
  });
});

function moduleUrl(source: string): string {
  const folder = tree({ 'module.cjs': source });
  return pathToFileURL(`${folder}/module.cjs`).href;
}

const REPORTING_RULE = [
  'module.exports = { create(context) {',
  "  return { Program(node) { context.report({ node, message: 'hit' }); } };",
  '} };',
].join('\n');

function linted(rule: Rule.RuleModule) {
  return new Linter().verify('const a = 1;', [
    { plugins: { sample: { rules: { rule } } }, rules: { 'sample/rule': 'error' } },
  ]);
}

function whole(module: unknown): unknown {
  return module;
}

describe('rules and parsers loaded when first used', () => {
  it('reads a rule without meta or plain fields from its data', () => {
    const decode = (encoded: unknown): unknown => encoded;

    expect([
      ruleDataOf({}, decode),
      ruleDataOf({ meta: { a: 1 }, fields: { b: 2 } }, decode),
    ]).toEqual([{}, { meta: { a: 1 }, fields: { b: 2 } }]);
  });

  it('gives a lazy rule without meta only its fields, and runs the rule of its module', () => {
    const url = moduleUrl(REPORTING_RULE);
    const rule = lazyRule({ url, pick: whole }, { fields: { fixable: 'code' } });

    expect(Object.keys(rule).sort()).toEqual(['create', 'fixable']);
    expect(linted(rule).map(({ message }) => message)).toEqual(['hit']);
  });

  it('refuses a module that holds no rule', () => {
    const url = moduleUrl("module.exports = { create: 'no' };");

    expect(() => linted(lazyRule({ url, pick: whole }, {}))).toThrow(
      `${url} does not hold an ESLint rule`,
    );
  });

  it('refuses a module that does not hold the value the policy names', () => {
    const url = moduleUrl('module.exports = {};');

    expect(() => loadedValue({ url, pick: () => undefined })).toThrow(
      `${url} does not hold the value nitpicker's lint policy names`,
    );
  });

  it('calls the method of a lazy parser and refuses a module without it', () => {
    const url = moduleUrl('module.exports = { parseForESLint(code) { return { ast: code }; } };');
    const parser = policyLazyParser(
      'sample',
      { url, pick: whole },
      { methods: ['parseForESLint'] },
    );
    const lacking = policyLazyParser(
      'sample',
      { url, pick: () => ({}) },
      { methods: ['parseForESLint'] },
    );
    const plain = policyLazyParser(
      'sample',
      { url, pick: () => 'text' },
      { methods: ['parseForESLint'] },
    );

    expect(parser.parseForESLint('code')).toEqual({ ast: 'code' });
    expect(() => lacking.parseForESLint('code')).toThrow(`${url} has no parseForESLint`);
    expect(() => plain.parseForESLint('code')).toThrow(`${url} has no parseForESLint`);
  });

  it('refuses parser data that names no parseForESLint method', () => {
    const url = moduleUrl('module.exports = {};');

    expect(() => policyLazyParser('sample', { url, pick: whole }, { methods: [] })).toThrow(
      'The registry data of the parser sample names no parseForESLint method',
    );
  });
});
