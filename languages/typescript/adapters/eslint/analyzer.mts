import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkoutModulePath } from '../../../../shared/paths/checkout-module.mts';

import { CODING_STANDARDS } from '../../preset/checks/constants.mts';
import { CARRIED_VARIABLE } from '../../preset/eslint-config/production/carried-variable.mts';
import { STANDARDS_OPTION } from './carried/standards/beside-lint.mts';

const runnerPath = checkoutModulePath(
  path.join(fileURLToPath(new URL('../', import.meta.url)), 'eslint-runner.mjs'),
);

type EslintAnalyzerSettings = {
  readonly name: string;
  readonly version?: string | undefined;
  readonly configurationHash?: string | undefined;
  readonly exclusions?: readonly string[] | undefined;
  readonly configRelativePath: string;
  readonly patterns: readonly string[];
  readonly policyFiles?: readonly string[] | undefined;
  readonly environment?: Readonly<Record<string, string | undefined>> | undefined;
  readonly timeoutMs?: number | undefined;
  readonly shardWeight?: number | undefined;
  readonly policyFromPackage?: true | undefined;
  readonly colocatedWith?: string | undefined;
  readonly carriedBy?: string | undefined;
  readonly carries?: true | undefined;
  readonly eslintTimeoutMs?: number | undefined;
  readonly eslintCliPath?: string | undefined;
};

type EslintInvocationRoots = {
  readonly projectRoot: string;
  readonly policyRoot: string;
  readonly toolRoot: string;
  readonly liveProjectRoot: string | undefined;
  readonly carried?: readonly string[] | undefined;
  readonly carriedArguments?: Readonly<Record<string, readonly string[]>> | undefined;
};

type EslintInvocation = { command: string; args: string[]; cwd: string; launch: 'hosted' };

type OptionalArgumentSettings = {
  readonly liveProjectRoot: string | undefined;
  readonly eslintTimeoutMs?: number | undefined;
  readonly eslintCliPath?: string | undefined;
};

function invocationOf(
  settings: EslintAnalyzerSettings,
  roots: EslintInvocationRoots,
): EslintInvocation {
  const { name, configRelativePath, patterns, policyFiles = [], environment = {} } = settings;
  const { projectRoot, policyRoot, toolRoot, liveProjectRoot, carried = [] } = roots;
  const standards = roots.carriedArguments?.[CODING_STANDARDS];
  const carriedEnvironment = carried.length === 0 ? {} : { [CARRIED_VARIABLE]: carried.join(',') };
  const args = [
    runnerPath,
    '--analyzer-name',
    name,
    '--project-root',
    projectRoot,
    '--policy-root',
    policyRoot,
    '--tool-root',
    toolRoot,
    '--config',
    configRelativePath,
    ...optionalArguments({ ...settings, liveProjectRoot }),
    ...environmentArguments({ ...environment, ...carriedEnvironment }),
    ...patterns.flatMap((pattern) => ['--pattern', pattern]),
    ...policyFiles.flatMap((policyFile) => ['--policy-file', policyFile]),
    ...(standards === undefined ? [] : [STANDARDS_OPTION, JSON.stringify(standards)]),
  ];
  return { command: process.execPath, args, cwd: toolRoot, launch: 'hosted' };
}

export function createEslintAnalyzer(settings: EslintAnalyzerSettings): {
  readonly name: string;
  readonly requiresDependencies: boolean;
  readonly concurrencyGroup?: string;
  readonly createInvocation: (roots: EslintInvocationRoots) => EslintInvocation;
  readonly [field: string]: unknown;
} {
  const {
    patterns,
    exclusions,
    shardWeight = 1,
    policyFromPackage = false,
    colocatedWith,
    carriedBy,
    carries,
  } = settings;
  return {
    name: settings.name,
    version: settings.version,
    configurationHash: settings.configurationHash,
    exclusions,
    lintedGlobs: { include: patterns, exclude: exclusions },
    timeoutMs: settings.timeoutMs,
    shardWeight,
    ...(colocatedWith === undefined ? {} : { colocatedWith }),
    ...(carriedBy === undefined ? {} : { carriedBy }),
    ...(carries === undefined ? {} : { carries }),
    requiresDependencies: true,
    ...(policyFromPackage ? {} : { concurrencyGroup: 'eslint-snapshot-dependencies' }),
    createInvocation(roots) {
      return invocationOf(settings, roots);
    },
  };
}

function optionalArguments({
  liveProjectRoot,
  eslintTimeoutMs,
  eslintCliPath,
}: OptionalArgumentSettings): string[] {
  const args: string[] = [];
  if (liveProjectRoot !== undefined) {
    args.push('--live-project-root', liveProjectRoot);
  }
  if (eslintTimeoutMs !== undefined) {
    args.push('--timeout-ms', String(eslintTimeoutMs));
  }
  if (eslintCliPath !== undefined) {
    args.push('--eslint-cli', eslintCliPath);
  }
  return args;
}

function environmentArguments(environment: Readonly<Record<string, string | undefined>>): string[] {
  return Object.entries(environment).flatMap(([environmentName, value]) => [
    '--environment',
    `${environmentName}=${String(value)}`,
  ]);
}
