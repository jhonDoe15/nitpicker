import { ESLint, type Linter } from 'eslint';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import presetConfig from '../defaults/eslint.config.mts';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import errorsConfig from './policies/errors.config.mts';
import {
  RULE_EXCEPTION_ENTRY,
  applyMatchingRuleExceptions,
  applyRuleExceptions,
  checkExceptionRules,
} from './exceptions.mts';
import { resolveHeadPolicy } from '../head-policy.mts';

const rule = 'nitpicker/preserve-error-cause';
const exception = { rule, paths: ['src/legacy/**'], reason: 'Legacy rewrite' };

async function ruleSeverity(config: Linter.Config[], file: string, name = rule) {
  const eslint = new ESLint({
    cwd: path.resolve(import.meta.dirname, '../defaults'),
    overrideConfigFile: true,
    overrideConfig: config,
  });
  const result: unknown = await eslint.calculateConfigForFile(file);
  return listOf(fieldOf(fieldOf(result, 'rules'), name))[0];
}

describe('strict rule exceptions', () => {
  it('leaves out a config block whose files list is empty, which ESLint rejects', () => {
    const scoped = { files: ['src/**/*.ts'], rules: { [rule]: 'error' as const } };
    const global = { rules: { [rule]: 'error' as const } };

    const config = applyRuleExceptions([scoped, { ...scoped, files: [] }, global], []);

    expect(config).toEqual([scoped, global]);
  });

  it('turns the rule off only for the configured paths', async () => {
    const config = applyRuleExceptions(presetConfig, [exception]);
    await expect(ruleSeverity(config, 'src/legacy/old.ts')).resolves.toBe(0);
    await expect(ruleSeverity(config, 'src/fresh/new.ts')).resolves.toBe(2);
  });

  it('leaves the config untouched without exceptions', () => {
    expect(applyRuleExceptions(presetConfig, [])).toEqual(presetConfig);
  });

  it('leaves exceptions for the shared file limits to the structure check', () => {
    const fileLimit = {
      rule: 'file-lines-limit',
      paths: ['src/big/**'],
      reason: 'Generated tables',
    };
    expect(applyRuleExceptions(presetConfig, [fileLimit])).toEqual(presetConfig);
  });

  it('leaves exceptions for mutants hidden by an ignore comment to the mutation check', () => {
    const ignoredMutant = { rule: 'mutant-ignored', paths: ['src/gen/**'], reason: 'Generated' };
    expect(applyRuleExceptions(presetConfig, [ignoredMutant])).toEqual(presetConfig);
  });

  it('leaves exceptions for the hygiene and package checks to their own analyzers', () => {
    const rules = ['committed-env-file', 'large-file', 'unused-dependency'];
    const lifted = rules.map((name) => ({ rule: name, paths: ['config/**'], reason: 'Fixture' }));
    expect(applyRuleExceptions(presetConfig, lifted)).toEqual(presetConfig);
  });

  it('lifts the dev dependency rule for the configured paths', async () => {
    const devDependency = 'nitpicker/no-dev-dependency-in-production';
    const config = applyRuleExceptions(presetConfig, [
      { rule: devDependency, paths: ['src/bundled/**'], reason: 'Bundled into one file' },
    ]);
    await expect(ruleSeverity(config, 'src/bundled/a.ts', devDependency)).resolves.toBe(0);
    await expect(ruleSeverity(config, 'src/main/a.ts', devDependency)).resolves.toBe(2);
  });

  it('leaves exceptions for a dependency boundary rule to the architecture check', () => {
    const boundary = {
      rule: 'domain-does-not-import-node-io',
      paths: ['src/legacy/**'],
      reason: 'Legacy rewrite',
    };
    expect(applyRuleExceptions(presetConfig, [boundary])).toEqual(presetConfig);
  });

  it('leaves exceptions for the reuse rules to the structure and coupling checks', () => {
    const reuseRules = [
      'shared-used-by-one-feature',
      'duplicate-definition',
      'sibling-copy-edit',
      'exported-name-collision',
      'redefined-library-component',
      'new-icon-asset',
    ];
    const exceptions = reuseRules.map((name) => ({ ...exception, rule: name }));
    expect(applyRuleExceptions(presetConfig, exceptions)).toEqual(presetConfig);
  });

  it('leaves exceptions for the component story check to the structure check', () => {
    const story = { rule: 'component-story-missing', paths: ['src/ui/Badge.tsx'], reason: 'None' };
    expect(applyRuleExceptions(presetConfig, [story])).toEqual(presetConfig);
  });

  it('fails for a rule the preset does not define', () => {
    expect(() =>
      applyRuleExceptions(presetConfig, [{ ...exception, rule: 'nitpicker/nope' }]),
    ).toThrow(/unknown rules: nitpicker\/nope/);
  });

  it('leaves a rule it does not know to the project layer when the project config may add it', () => {
    const unknown = { ...exception, rule: 'no-alert' };
    const config = applyRuleExceptions(presetConfig, [unknown], { projectRules: true });

    expect(config.at(-1)).toEqual({
      name: RULE_EXCEPTION_ENTRY,
      files: ['src/legacy/**'],
      rules: { 'no-alert': 'off' },
    });
    expect(() => {
      checkExceptionRules(presetConfig, config.slice(-1));
    }).toThrow('nitpicker.config.json "exceptions" name unknown rules: no-alert.');
  });

  it('leaves the function-scoped nitpicker rules to the analyzers that report them', async () => {
    const config = applyRuleExceptions(presetConfig, [
      { rule: 'function-lines-limit', paths: ['src/legacy/**'], function: 'big', reason: 'Legacy' },
      {
        rule: 'changed-branch-coverage',
        paths: ['src/legacy/**'],
        function: 'f',
        reason: 'Legacy',
      },
      exception,
    ]);
    await expect(ruleSeverity(config, 'src/legacy/old.ts')).resolves.toBe(0);
    await expect(ruleSeverity(config, 'src/fresh/new.ts')).resolves.toBe(2);
  });

  it('lifts a rule in a narrower production analyzer and ignores rules it does not run', async () => {
    const silentCatch = 'nitpicker/no-silent-catch';
    const config = applyMatchingRuleExceptions(errorsConfig, [
      { rule: silentCatch, paths: ['src/legacy/**'], reason: 'Legacy rewrite' },
      { rule: 'max-statements', paths: ['src/legacy/**'], reason: 'Lint only' },
    ]);
    await expect(ruleSeverity(config, 'src/legacy/old.ts', silentCatch)).resolves.toBe(0);
    await expect(ruleSeverity(config, 'src/fresh/new.ts', silentCatch)).resolves.toBe(2);
  });

  it('leaves out an exception from a rule that a policy has but does not turn on', () => {
    const known = { create: () => ({}) };
    const plugins = { nitpicker: { rules: { 'no-null': known, 'no-eval': known } } };
    const config = [{ plugins, rules: { 'nitpicker/no-null': 'error' as const } }];
    const exceptions = ['nitpicker/no-eval', 'nitpicker/no-null'].map((name) => ({
      rule: name,
      paths: ['src/legacy/**'],
    }));

    expect(applyMatchingRuleExceptions(config, exceptions).slice(1)).toEqual([
      {
        name: RULE_EXCEPTION_ENTRY,
        files: ['src/legacy/**'],
        rules: { 'nitpicker/no-null': 'off' },
      },
    ]);
  });

  it.each([
    'nitpicker/no-default-export',
    'nitpicker/no-null',
    'nitpicker/no-promise-chain',
    'nitpicker/no-ui-framework-in-domain',
  ])('keeps %s on under a no-restricted-syntax exception', async (name) => {
    const config = applyRuleExceptions(presetConfig, [
      { rule: 'no-restricted-syntax', paths: ['src/main/**'], reason: 'Legacy rewrite' },
    ]);
    const file = 'src/main/features/billing/domain/invoice.ts';
    await expect(ruleSeverity(config, file, 'no-restricted-syntax')).resolves.toBe(0);
    await expect(ruleSeverity(config, file, name)).resolves.toBe(2);
  });

  it('accepts exception blocks that name no rules', () => {
    expect(() => {
      checkExceptionRules(presetConfig, [{ files: ['src/**'] }]);
    }).not.toThrow();
  });

  it('travels through the head policy', () => {
    expect(resolveHeadPolicy({ exceptions: [exception] }).exceptions).toEqual([exception]);
  });
});
