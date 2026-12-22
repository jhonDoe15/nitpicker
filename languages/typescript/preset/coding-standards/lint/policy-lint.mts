import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { ESLint, type Linter } from 'eslint';
import { checkoutModulePath } from '../../../../../shared/paths/checkout-module.mts';
import type { Trace } from '../../../../../shared/engine/engine-rows.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fieldOf, listOf, objectOf } from '../../../../../shared/values/readers.mts';
import type { LintMessage, LintResult } from '../../../adapters/oxlint/plan/oxlint-shapes.mts';
import { readHeadPolicy } from '../../../adapters/typed/head-policy.mts';
import { lintWithEngine } from './engine-lint.mts';
import { parseOutcome } from './parse-failures.mts';
import { linterConfigs } from '../../eslint-config/typed/config-types.mts';

export type { LintMessage, LintResult };

type PolicyLint = {
  readonly root: string;
  readonly policyRoot: string;
  readonly files: readonly string[];
  readonly environment: Environment;
  readonly trace?: Trace | undefined;
  readonly routes?: Routes;
};

type Routes = {
  readonly engine: typeof lintWithEngine;
  readonly headPolicy: typeof readHeadPolicy;
};

const ROUTES: Routes = { engine: lintWithEngine, headPolicy: readHeadPolicy };

const POLICY_CONFIG =
  'languages/typescript/preset/eslint-config/policies/coding-standards.config.mjs';

const sourcePath: (file: string) => string = checkoutModulePath;

function policyConfigPath(policyRoot: string): string {
  return sourcePath(path.join(policyRoot, POLICY_CONFIG));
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

function plainMessage(message: Linter.LintMessage): LintMessage {
  return {
    ruleId: message.ruleId ?? undefined,
    message: message.message,
    severity: message.severity,
    line: message.line,
    column: message.column,
    ...(message.fatal === true ? { fatal: true } : {}),
    ...(message.endLine === undefined ? {} : { endLine: message.endLine }),
    ...(message.endColumn === undefined ? {} : { endColumn: message.endColumn }),
  };
}

async function policyEslint({ root, policyRoot }: PolicyLint): Promise<ESLint> {
  return new ESLint({
    cwd: root,
    overrideConfigFile: true,
    overrideConfig: await policyConfig(policyRoot),
    allowInlineConfig: false,
  });
}

async function lintWithEslint(request: PolicyLint): Promise<LintResult[]> {
  const { files } = request;
  const eslint = await policyEslint(request);
  const results = await eslint.lintFiles([...files]);
  return results.map((result) => ({
    filePath: result.filePath,
    messages: result.messages.map(plainMessage),
  }));
}

function byFile(left: LintResult, right: LintResult): number {
  return left.filePath.localeCompare(right.filePath);
}

async function engineResults(request: PolicyLint): Promise<LintResult[]> {
  const { root, files, environment, trace, routes = ROUTES } = request;
  const eslint = await policyEslint(request);
  const linted = await routes.engine({ eslint, root, files, environment, trace });
  if (linted === undefined) {
    return lintWithEslint(request);
  }
  const outcomes = await Promise.all(linted.unparsed.map((file) => parseOutcome(eslint, file)));
  const refused = outcomes.flatMap((outcome) => (outcome.parsed ? [] : [outcome.result]));
  const accepted = outcomes.flatMap((outcome) => (outcome.parsed ? [outcome.file] : []));
  const relinted =
    accepted.length === 0 ? [] : await lintWithEslint({ ...request, files: accepted });
  return [...linted.results, ...refused, ...relinted].sort(byFile);
}

export async function lintPolicy(request: PolicyLint): Promise<LintResult[]> {
  if (request.files.length === 0) {
    return [];
  }
  if ((request.routes ?? ROUTES).headPolicy().tools.eslint?.engine === 'eslint') {
    return lintWithEslint(request);
  }
  return engineResults(request);
}
