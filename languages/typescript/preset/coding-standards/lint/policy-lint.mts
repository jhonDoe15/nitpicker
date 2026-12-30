import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { ESLint, type Linter } from 'eslint';
import { checkoutModulePath } from '../../../../../shared/paths/checkout-module.mts';
import type { Trace } from '../../../../../shared/engine/engine-rows.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fieldOf, listOf, objectOf } from '../../../../../shared/values/readers.mts';
import type { LintMessage, LintResult } from '../../../adapters/oxlint/plan/oxlint-shapes.mts';
import { type EngineLint, type EngineLinted, lintWithEngine } from './engine-lint.mts';
import { configKeyOf } from '../../../adapters/oxlint/plan/configs/config-key.mts';
import { sharedByKey } from '../../../adapters/oxlint/plan/configs/config-resolver.mts';
import { parseOutcome } from './parse-failures.mts';
import { linterConfigs } from '../../eslint-config/typed/config-types.mts';

export type { LintMessage, LintResult };

type PolicyLint = {
  readonly root: string;
  readonly policyRoot: string;
  readonly files: readonly string[];
  readonly environment: Environment;
  readonly trace?: Trace | undefined;
  readonly engine?: typeof lintWithEngine;
};

const POLICY_CONFIG =
  'languages/typescript/preset/eslint-config/policies/coding-standards.config.mjs';

function policyConfigPath(policyRoot: string): string {
  return checkoutModulePath(path.join(policyRoot, POLICY_CONFIG));
}

async function policyConfig(policyRoot: string): Promise<Linter.Config[]> {
  const loaded: unknown = await import(pathToFileURL(policyConfigPath(policyRoot)).href);
  const build = fieldOf(loaded, 'codingStandardsConfig');
  if (!isConfigBuilder(build)) {
    throw new TypeError('The coding standards configuration exports no codingStandardsConfig');
  }
  return linterConfigs(listOf(build()).flatMap((entry) => objectOf(entry) ?? []));
}

function isConfigBuilder(value: unknown): value is () => unknown {
  return typeof value === 'function';
}

async function policyConfigs({ root, policyRoot }: PolicyLint): Promise<{
  readonly eslint: ESLint;
  readonly configOf: EngineLint['configOf'];
}> {
  const entries = await policyConfig(policyRoot);
  const eslint = new ESLint({
    cwd: root,
    overrideConfigFile: true,
    overrideConfig: entries,
    allowInlineConfig: false,
  });
  async function calculated(file: string): Promise<unknown> {
    const config: unknown = await eslint.calculateConfigForFile(file);
    return config;
  }
  const keyOf = configKeyOf(entries);
  return {
    eslint,
    configOf: keyOf === undefined ? calculated : sharedByKey(keyOf, root, calculated),
  };
}

function byFile(left: LintResult, right: LintResult): number {
  return left.filePath.localeCompare(right.filePath);
}

async function unreadResult(
  eslint: ESLint,
  { file, reason }: EngineLinted['unparsed'][number],
): Promise<LintResult> {
  const outcome = await parseOutcome(eslint, file);
  return outcome.parsed ? refusedByEngine(file, reason) : outcome.result;
}

function refusedByEngine(file: string, reason: string): LintResult {
  const message = `nitpicker's engine cannot read this file: ${reason}`;
  return {
    filePath: file,
    messages: [{ ruleId: undefined, fatal: true, severity: 2, message, line: 0, column: 0 }],
  };
}

export async function lintPolicy(request: PolicyLint): Promise<LintResult[]> {
  const { root, files, environment, trace, engine = lintWithEngine } = request;
  if (files.length === 0) {
    return [];
  }
  const { eslint, configOf } = await policyConfigs(request);
  const linted = await engine({ configOf, root, files, environment, trace });
  const unread = await Promise.all(linted.unparsed.map((each) => unreadResult(eslint, each)));
  return [...linted.results, ...unread].sort(byFile);
}
