import path from 'node:path';
import { ESLint, type Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { fieldOf, fieldsOf } from '../../../../../../shared/values/readers.mts';
import { type ConfigPlan, configPlan } from '../engine-plan.mts';
import { configData } from './config-data.mts';

const tree = scratchTrees('nitpicker-config-data-');

const FILES = ['a.test.ts', 'a.ts', 'b.js', 'dist/d.ts', 'lib/c.ts', 'lib/deep/e.ts'];

const rule = (meta: object) => ({ meta, create: () => ({}) });

const typed = {
  rules: {
    checked: rule({
      docs: { requiresTypeChecking: true },
      messages: { found: 'Found' },
      schema: [
        {
          type: 'object',
          properties: { strict: { type: 'boolean', default: true }, names: { type: 'array' } },
          additionalProperties: false,
        },
      ],
    }),
    filled: rule({ defaultOptions: [{ a: 1, b: { c: 2 } }], schema: { type: 'array' } }),
    quiet: rule({ schema: [] }),
  },
};
const otherTyped = { rules: { quiet: rule({ messages: { other: 'Other' }, schema: [] }) } };

const every = { files: ['**/*.ts'], plugins: { typed } };

function isConfig(entry: object): entry is Linter.Config {
  return !Array.isArray(entry);
}

async function planOf(entries: readonly object[]): Promise<ConfigPlan> {
  const root = tree({});
  const { textFor } = await configData(root, entries.filter(isConfig));
  return configPlan({ root, environment: process.env }, FILES, textFor(FILES));
}

function enabled(rules: unknown): Record<string, unknown> {
  return Object.fromEntries(
    Object.entries(fieldsOf(rules)).filter(([, setting]) => fieldOf(setting, '0') !== 0),
  );
}

async function byEslint(entries: readonly object[]) {
  const cwd = tree({});
  const eslint = new ESLint({
    cwd,
    overrideConfigFile: true,
    overrideConfig: entries.filter(isConfig),
  });
  const told = await Promise.all(
    FILES.map(async (file) => {
      const config: unknown = await eslint.calculateConfigForFile(path.join(cwd, file));
      return config === undefined
        ? []
        : [[file, enabled(fieldOf(config, 'rules')), fieldOf(config, 'settings') ?? {}] as const];
    }),
  );
  return told.flat();
}

const ACCEPTED: Readonly<Record<string, readonly object[]>> = {
  'a later severity keeps the options': [
    { ...every, rules: { 'typed/checked': ['error', { strict: false }] } },
    { files: ['**/*.test.ts'], rules: { 'typed/checked': 'warn' } },
    { files: ['lib/**'], rules: { 'typed/checked': [1, { names: ['x'] }] } },
  ],
  'a rule that is off and on again': [
    { ...every, rules: { 'typed/checked': ['error', { names: ['x'] }], 'no-var': 'error' } },
    { files: ['**/*.test.ts'], rules: { 'typed/checked': 'off', 'no-var': 0 } },
    { files: ['a.test.ts'], rules: { 'typed/checked': 2 } },
  ],
  'defaults of a rule': [
    { ...every, rules: { 'typed/filled': ['error', { b: { d: 3 } }], 'no-console': 'error' } },
    { files: ['lib/**'], rules: { 'typed/filled': 'warn', 'typed/quiet': ['warn'] } },
  ],
  'settings that merge': [
    { ...every, settings: { b: { one: 1, two: [1, 2] }, a: 'x' } },
    { files: ['**/*.test.ts'], settings: { b: { two: [3], three: 'y' }, a: { now: 1 } } },
  ],
  'ignored files and folders': [
    { ...every, rules: { 'no-var': 'error' } },
    { ignores: ['dist/', 'lib/**', '!lib/c.ts'] },
    { files: ['**/*.ts'], ignores: ['*.test.ts'], rules: { 'no-eval': 'error' } },
  ],
  'patterns that are functions': [
    { files: [(file: string) => file.endsWith('a.ts')], rules: { 'no-var': 'error' } },
    { files: [['lib/**', (file: string) => file.endsWith('.ts')]], rules: { 'no-eval': 'error' } },
    { ignores: [(file: string) => file.endsWith('deep/')] },
  ],
  'options a rule refuses where it is off': [
    { ...every, rules: { 'typed/checked': 'error' } },
    { files: ['b.js'], plugins: { typed }, rules: { 'typed/checked': ['off', { nope: 1 }] } },
  ],
  'two plugins of one name that share no file': [
    { files: ['*.ts'], plugins: { typed }, rules: { 'typed/quiet': 'error' } },
    { files: ['lib/**/*.ts'], plugins: { typed: otherTyped }, rules: { 'typed/quiet': 'warn' } },
  ],
  'a mistake that no linted file meets': [
    { ...every, rules: { 'no-var': 'error' } },
    { files: ['missing/**'], languageOptions: { globals: { ' x': true } } },
    { files: ['missing/**'], rules: { 'typed/absent': 'error', 'no-var': 'loud' } },
  ],
};

const REFUSED: Readonly<Record<string, readonly object[]>> = {
  'options the schema does not allow': [
    { ...every, rules: { 'typed/checked': ['error', { nope: 1 }] } },
  ],
  'a rule the plugin does not have': [{ ...every, rules: { 'typed/absent': 'error' } }],
  'a rule of a plugin nobody gives': [{ files: ['**/*.ts'], rules: { 'absent/rule': 'error' } }],
  'a severity that does not exist': [{ ...every, rules: { 'no-var': 'loud' } }],
  'a global with a space': [{ ...every, languageOptions: { globals: { ' x': true } } }],
  'two plugins of one name for one file': [
    every,
    { files: ['a.ts'], name: 'other', plugins: { typed: otherTyped } },
  ],
};

describe.skipIf(findEngine(process.env) === undefined)('a lint config given to the engine', () => {
  it.each(Object.entries(ACCEPTED))('means what ESLint makes of it: %s', async (_, entries) => {
    const { groups } = await planOf(entries);
    const told = groups.flatMap(({ files, rules, settings }) =>
      files.map((file) => [file, rules, settings] as const),
    );

    expect(told.sort(([left], [right]) => (left < right ? -1 : 1))).toEqual(
      await byEslint(entries),
    );
  });

  it.each(Object.entries(REFUSED))('is refused as ESLint refuses it: %s', async (_, entries) => {
    const [refusal] = await Promise.allSettled([byEslint(entries)]);
    const reason: unknown = fieldOf(refusal, 'reason');

    expect(reason).toBeInstanceOf(Error);
    await expect(planOf(entries)).rejects.toThrow(String(fieldOf(reason, 'message')));
  });

  it('describes the rules that are on', async () => {
    const plan = await planOf(ACCEPTED['two plugins of one name that share no file'] ?? []);
    const checked = await planOf([
      { ...every, rules: { 'typed/checked': 'error', 'typed/filled': 'off' } },
    ]);

    expect([plan.typedPluginRules, plan.ruleMessages]).toEqual([[], { 'typed/quiet': {} }]);
    expect(checked.typedPluginRules).toEqual(['typed/checked']);
    expect(checked.ruleMessages).toEqual({ 'typed/checked': { found: 'Found' } });
  });
});
