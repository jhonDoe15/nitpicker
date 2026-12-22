import path from 'node:path';
import { RULES_TOOL } from '../rules/rule-hints.mts';
import { createToolContext, mutationVersions, toolVersions } from './python-tools.mts';
import { TEST_CONSOLE_TOOL } from './test-results/console-output.mts';
import { FACTS_TOOL } from './facts/python-facts.mts';
import { mutationScopeArguments } from '../../../core/tooling/runner-arguments.mts';
import {
  configurationFiles as languageConfigurationFiles,
  configurationHash,
} from '../../../core/tooling/runner-language/analyzers/language-files.mts';
import {
  ANALYZER_TIMEOUT_MS,
  mutationRun,
  UNRESOLVED_VERSION,
} from '../../../core/tooling/runner-language/analyzers/runner-analyzer.mts';
import { checkoutModulePath } from '../../../shared/paths/checkout-module.mts';
import type {
  AnalyzerProbes,
  AnalyzerSettings,
  InvocationContext,
  PythonAnalyzer,
  PythonInvocation,
  VersionReader,
} from './typed/context/analyzer-types.mts';
import { EXECUTION_INPUTS } from '../../../shared/input-sets/inputs.mts';
import { textsOf } from '../../../shared/values/readers.mts';

export const PYTHON_ANALYZER_NAME = 'python';
export const MUTATION_ANALYZER_NAME = 'mutation';
const runnerPath = checkoutModulePath(path.join(import.meta.dirname, 'python-runner.mjs'));
const PYTHON_FILES = { language: 'python', runnerPath, skippedFolders: ['__pycache__'] };

export function configurationFiles(): string[] {
  return languageConfigurationFiles(PYTHON_FILES);
}

function hashConfiguration(settings: AnalyzerSettings, part: string): string {
  return configurationHash(PYTHON_FILES, [part, settings]);
}

function resolveVersion(
  liveProjectRoot: string,
  versions: VersionReader,
  { settings, probes }: { settings: AnalyzerSettings; probes: AnalyzerProbes },
): string {
  return versions(
    createToolContext({
      projectRoot: liveProjectRoot,
      liveRoot: liveProjectRoot,
      settings,
      probes,
    }),
  );
}

function pythonInvocation(
  settings: AnalyzerSettings,
  part: string,
): (context: InvocationContext) => PythonInvocation {
  return ({ projectRoot, liveProjectRoot, toolRoot, baselineMovesFile, mutationScope }) => ({
    command: process.execPath,
    args: [
      runnerPath,
      '--part',
      part,
      '--project-root',
      projectRoot,
      '--live-root',
      liveProjectRoot,
      ...(Object.keys(settings).length === 0
        ? []
        : ['--python-settings', JSON.stringify(settings)]),
      ...(part === PYTHON_ANALYZER_NAME && baselineMovesFile !== undefined
        ? ['--baseline-moves-file', baselineMovesFile]
        : []),
      ...(part === MUTATION_ANALYZER_NAME
        ? mutationScopeArguments(mutationScope === undefined ? undefined : textsOf(mutationScope))
        : []),
    ],
    cwd: toolRoot,
  });
}

function pythonAnalyzer(settings: AnalyzerSettings, probes: AnalyzerProbes): PythonAnalyzer {
  return {
    name: PYTHON_ANALYZER_NAME,
    inputs: EXECUTION_INPUTS,
    publishesModuleImports: true,
    version: UNRESOLVED_VERSION,
    resolveVersion: (liveProjectRoot) =>
      resolveVersion(liveProjectRoot, toolVersions, { settings, probes }),
    configurationHash: hashConfiguration(settings, PYTHON_ANALYZER_NAME),
    exclusions: [],
    reportedTools: [
      'ruff',
      'ruff-format',
      'black',
      'coverage',
      'mypy',
      'pyright',
      'basedpyright',
      'structure',
      'crap',
      RULES_TOOL,
      'coverage-py',
      'duplicates',
      'coupling',
      'import-linter',
      'tests',
      'test-runtime',
      TEST_CONSOLE_TOOL,
      FACTS_TOOL,
      'dependencies',
    ],
    timeoutMs: ANALYZER_TIMEOUT_MS,
    createInvocation: pythonInvocation(settings, PYTHON_ANALYZER_NAME),
  };
}

function mutationAnalyzer(settings: AnalyzerSettings, probes: AnalyzerProbes): PythonAnalyzer {
  return {
    name: MUTATION_ANALYZER_NAME,
    inputs: EXECUTION_INPUTS,
    version: UNRESOLVED_VERSION,
    resolveVersion: (liveProjectRoot) =>
      resolveVersion(liveProjectRoot, mutationVersions, { settings, probes }),
    configurationHash: hashConfiguration(settings, MUTATION_ANALYZER_NAME),
    exclusions: [],
    reportedTools: ['mutmut'],
    ...mutationRun(PYTHON_ANALYZER_NAME, ['tests', 'test-runtime', 'dependencies']),
    createInvocation: pythonInvocation(settings, MUTATION_ANALYZER_NAME),
  };
}

export function createPythonAnalyzer(settings: AnalyzerSettings = {}): PythonAnalyzer {
  return pythonAnalyzer(settings, new Map());
}

export function createMutationAnalyzer(settings: AnalyzerSettings = {}): PythonAnalyzer {
  return mutationAnalyzer(settings, new Map());
}

export function createPythonAnalyzers(settings: AnalyzerSettings = {}): PythonAnalyzer[] {
  const probes: AnalyzerProbes = new Map();
  return [pythonAnalyzer(settings, probes), mutationAnalyzer(settings, probes)];
}
