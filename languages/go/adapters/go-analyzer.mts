import path from 'node:path';
import { toolVersions } from './execution/go-tools.mts';
import { GO_LINTER_TOOLS } from '../catalog/go-config.mts';
import { checkoutModulePath } from '../../../shared/paths/checkout-module.mts';
import { EXECUTION_INPUTS } from '../../../shared/input-sets/inputs.mts';
import {
  configurationHash,
  PACKAGE_ENTRY,
  probeVersion,
} from '../../../core/tooling/runner-language/analyzers/language-files.mts';
import {
  ANALYZER_TIMEOUT_MS,
  mutationRun,
  UNRESOLVED_VERSION,
  type RunnerInvocationContext,
  type RunnerLanguageAnalyzer,
} from '../../../core/tooling/runner-language/analyzers/runner-analyzer.mts';
import type { GoSettings } from './go-types.mts';

export const GO_ANALYZER_NAME = 'go';
export const GO_MUTATION_ANALYZER_NAME = 'mutation';
const GO_FILES = {
  language: 'go',
  runnerPath: checkoutModulePath(path.join(import.meta.dirname, 'go-runner.mjs')),
  testFile: /(?:\.test\.m[jt]s|_test\.go)$/u,
};

function goVersion(liveProjectRoot: string) {
  const version = probeVersion('go', ['version'], liveProjectRoot);
  if (version === undefined) {
    return 'go missing';
  }
  const cgo = probeVersion('go', ['env', 'CGO_ENABLED', 'CC'], liveProjectRoot)
    ?.split(/\s+/u)
    .join('/');
  return `${version} cgo=${cgo ?? 'unknown'}`;
}

function goInvocation(settings: GoSettings, part: string) {
  return ({ projectRoot, toolRoot, baselineMovesFile }: RunnerInvocationContext) => ({
    command: process.execPath,
    args: [
      PACKAGE_ENTRY,
      'go-analyzer',
      '--project-root',
      projectRoot,
      ...(part === GO_ANALYZER_NAME ? [] : ['--part', part]),
      ...(Object.keys(settings).length === 0 ? [] : ['--go-settings', JSON.stringify(settings)]),
      ...(baselineMovesFile === undefined ? [] : ['--baseline-moves-file', baselineMovesFile]),
    ],
    cwd: toolRoot,
  });
}

function resolveGoVersion(liveProjectRoot: string) {
  return [goVersion(liveProjectRoot), ...toolVersions()].join(' ');
}

function createGoAnalyzer(settings: GoSettings): RunnerLanguageAnalyzer {
  return {
    name: GO_ANALYZER_NAME,
    inputs: EXECUTION_INPUTS,
    version: UNRESOLVED_VERSION,
    resolveVersion: resolveGoVersion,
    configurationHash: configurationHash(GO_FILES, settings),
    exclusions: [],
    reportedTools: [
      'gofmt',
      'gofumpt',
      'goimports',
      ...GO_LINTER_TOOLS,
      'build',
      'tests',
      'race',
      'test-runtime',
      'coverage',
      'crap',
      'structure',
      'duplicates',
      'coupling',
      'entry-points',
      'facts',
      'deadcode',
      'dependencies',
    ],
    timeoutMs: ANALYZER_TIMEOUT_MS,
    createInvocation: goInvocation(settings, GO_ANALYZER_NAME),
  };
}

function createGoMutationAnalyzer(settings: GoSettings): RunnerLanguageAnalyzer {
  return {
    name: GO_MUTATION_ANALYZER_NAME,
    inputs: EXECUTION_INPUTS,
    version: UNRESOLVED_VERSION,
    resolveVersion: resolveGoVersion,
    configurationHash: configurationHash(GO_FILES, {
      ...settings,
      part: GO_MUTATION_ANALYZER_NAME,
    }),
    exclusions: [],
    reportedTools: [GO_MUTATION_ANALYZER_NAME],
    ...mutationRun(GO_ANALYZER_NAME, ['tests', 'test-runtime']),
    createInvocation: goInvocation(settings, GO_MUTATION_ANALYZER_NAME),
  };
}

export function createGoAnalyzers(settings: GoSettings = {}): RunnerLanguageAnalyzer[] {
  return [createGoAnalyzer(settings), createGoMutationAnalyzer(settings)];
}
