import { ESLint, type Linter } from 'eslint';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import errorsConfig from './policies/errors.config.mts';
import {
  RULE_EXCEPTION_ENTRY,
  applyMatchingRuleExceptions,
  checkExceptionRules,
} from './exceptions.mts';
import { resolveHeadPolicy } from '../head-policy.mts';
import { policyPart, wholePolicy } from '../test-support/policy-part.mts';

const rule = 'nitpicker/preserve-error-cause';
const exception = { rule, paths: ['src/legacy/**'], reason: 'Legacy rewrite' };

const presetConfig = await wholePolicy();

async function presetWith(...exceptions: readonly object[]) {
  return wholePolicy({ policy: { exceptions } });
}

async function liftedBy(...exceptions: readonly object[]) {
  return (await policyPart(['rule-exception'], { policy: { exceptions } })).slice(1);
}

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
  it('turns the rule off only for the configured paths', async () => {
    const config = await presetWith(exception);
    await expect(ruleSeverity(config, 'src/legacy/old.ts')).resolves.toBe(0);
    await expect(ruleSeverity(config, 'src/fresh/new.ts')).resolves.toBe(2);
  });

  it('adds nothing without exceptions', async () => {
    expect(await liftedBy()).toEqual([]);
  });

  it('leaves exceptions for the shared file limits to the structure check', async () => {
    const fileLimit = {
      rule: 'file-lines-limit',
      paths: ['src/big/**'],
      reason: 'Generated tables',
    };
    expect(await liftedBy(fileLimit)).toEqual([]);
  });

  it('leaves exceptions for mutants hidden by an ignore comment to the mutation check', async () => {
    const ignoredMutant = { rule: 'mutant-ignored', paths: ['src/gen/**'], reason: 'Generated' };
    expect(await liftedBy(ignoredMutant)).toEqual([]);
  });

  it('leaves exceptions for the hygiene and package checks to their own analyzers', async () => {
    const rules = ['committed-env-file', 'large-file', 'unused-dependency'];
    const lifted = rules.map((name) => ({ rule: name, paths: ['config/**'], reason: 'Fixture' }));
    expect(await liftedBy(...lifted)).toEqual([]);
  });

  it('lifts the dev dependency rule for the configured paths', async () => {
    const devDependency = 'nitpicker/no-dev-dependency-in-production';
    const config = await presetWith({
      rule: devDependency,
      paths: ['src/bundled/**'],
      reason: 'Bundled into one file',
    });
    await expect(ruleSeverity(config, 'src/bundled/a.ts', devDependency)).resolves.toBe(0);
    await expect(ruleSeverity(config, 'src/main/a.ts', devDependency)).resolves.toBe(2);
  });

  it('leaves exceptions for a dependency boundary rule to the architecture check', async () => {
    const boundary = {
      rule: 'domain-does-not-import-node-io',
      paths: ['src/legacy/**'],
      reason: 'Legacy rewrite',
    };
    expect(await liftedBy(boundary)).toEqual([]);
  });

  it('leaves exceptions for the reuse rules to the structure and coupling checks', async () => {
    const reuseRules = [
      'shared-used-by-one-feature',
      'duplicate-definition',
      'sibling-copy-edit',
      'exported-name-collision',
      'redefined-library-component',
      'new-icon-asset',
    ];
    const exceptions = reuseRules.map((name) => ({ ...exception, rule: name }));
    expect(await liftedBy(...exceptions)).toEqual([]);
  });

  it('leaves exceptions for the component story check to the structure check', async () => {
    const story = { rule: 'component-story-missing', paths: ['src/ui/Badge.tsx'], reason: 'None' };
    expect(await liftedBy(story)).toEqual([]);
  });

  it('fails for a rule the preset does not define', async () => {
    await expect(presetWith({ ...exception, rule: 'nitpicker/nope' })).rejects.toThrow(
      /unknown rules: nitpicker\/nope/,
    );
  });

  it('leaves a rule it does not know to the project layer when the project config may add it', async () => {
    const exceptions = [{ ...exception, rule: 'no-alert' }];
    const tools = { eslint: { precedence: ['nitpicker', 'project'] } };
    const config = await wholePolicy({ policy: { exceptions, tools } });

    expect(config.at(-1)).toEqual({
      name: RULE_EXCEPTION_ENTRY,
      files: ['src/legacy/**'],
      rules: { 'no-alert': 'off' },
      languageOptions: { globals: {} },
      plugins: {},
    });
    expect(() => {
      checkExceptionRules(presetConfig, config.slice(-1));
    }).toThrow('nitpicker.config.json "exceptions" name unknown rules: no-alert.');
  });

  it('leaves the function-scoped nitpicker rules to the analyzers that report them', async () => {
    const config = await presetWith(
      { rule: 'function-lines-limit', paths: ['src/legacy/**'], function: 'big', reason: 'Legacy' },
      {
        rule: 'changed-branch-coverage',
        paths: ['src/legacy/**'],
        function: 'f',
        reason: 'Legacy',
      },
      exception,
    );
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
    const config = await presetWith({
      rule: 'no-restricted-syntax',
      paths: ['src/main/**'],
      reason: 'Legacy rewrite',
    });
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
