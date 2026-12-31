import path from 'node:path';
import { EXECUTION_INPUTS } from '../../../shared/input-sets/inputs.mts';
import { checkoutModulePath } from '../../../shared/paths/checkout-module.mts';
import {
  configurationHash,
  PACKAGE_ENTRY,
  probeVersion,
} from '../../../core/tooling/runner-language/analyzers/language-files.mts';
import {
  ANALYZER_TIMEOUT_MS,
  mutationRun,
  UNRESOLVED_VERSION,
  type RunnerLanguageAnalyzer,
} from '../../../core/tooling/runner-language/analyzers/runner-analyzer.mts';
import {
  LIVE_ROOT_OPTION,
  RUST_ANALYZER_COMMAND,
  RUST_ANALYZER_NAME,
  RUST_BUILD_PART,
  RUST_DEPENDENCIES_ANALYZER_NAME,
  RUST_DEPENDENCY_TOOLS,
  RUST_MUTATION_ANALYZER_NAME,
  RUST_REPORTED_TOOLS,
  RUST_TESTS_ANALYZER_NAME,
  RUST_TEST_TOOLS,
} from '../catalog/rust-config.mts';

export type RustAnalyzer = RunnerLanguageAnalyzer & {
  readonly switchableParts: readonly string[];
  readonly sharesRunBuilds?: true;
};

const RUST_FILES = {
  language: 'rust',
  runnerPath: checkoutModulePath(path.join(import.meta.dirname, 'rust-runner.mjs')),
};

function probe(liveProjectRoot: string, tool: readonly string[]): string {
  return (
    probeVersion('cargo', [...tool, '--version'], liveProjectRoot) ??
    ['cargo', ...tool, 'missing'].join(' ')
  );
}

function resolveVersion(partTools: readonly string[]) {
  const own = partTools.map((tool) => [tool]);
  return (liveProjectRoot: string) =>
    [[], ['clippy'], ['fmt'], ...own].map((tool) => probe(liveProjectRoot, tool)).join(' ');
}

function rustAnalyzer(
  name: string,
  { reportedTools, partTools }: { reportedTools: readonly string[]; partTools: readonly string[] },
): RustAnalyzer {
  return {
    name,
    inputs: EXECUTION_INPUTS,
    version: UNRESOLVED_VERSION,
    resolveVersion: resolveVersion(partTools),
    configurationHash: configurationHash(RUST_FILES, { part: name }),
    exclusions: [],
    reportedTools,
    switchableParts: [RUST_BUILD_PART],
    timeoutMs: ANALYZER_TIMEOUT_MS,
    createInvocation: ({ projectRoot, liveProjectRoot, toolRoot }) => ({
      command: process.execPath,
      args: [
        PACKAGE_ENTRY,
        RUST_ANALYZER_COMMAND,
        '--project-root',
        projectRoot,
        ...(liveProjectRoot === undefined ? [] : [LIVE_ROOT_OPTION, liveProjectRoot]),
        ...(name === RUST_ANALYZER_NAME ? [] : ['--part', name]),
      ],
      cwd: toolRoot,
    }),
  };
}

/**
 * The Rust analyzers: the build, format, lint and file-limit checks; the tests under coverage;
 * mutation testing of the change, after the tests; and the dependency checks. Each runs on its own,
 * so a missing tool fails only its own part. `"disable": ["build"]` keeps them all but turns their
 * cargo steps off: a source-only run.
 */
export function createRustAnalyzers(): RustAnalyzer[] {
  return [
    {
      ...rustAnalyzer(RUST_ANALYZER_NAME, { reportedTools: RUST_REPORTED_TOOLS, partTools: [] }),
      sharesRunBuilds: true,
    },
    rustAnalyzer(RUST_TESTS_ANALYZER_NAME, {
      reportedTools: RUST_TEST_TOOLS,
      partTools: ['llvm-cov', 'nextest'],
    }),
    {
      ...rustAnalyzer(RUST_MUTATION_ANALYZER_NAME, {
        reportedTools: [RUST_MUTATION_ANALYZER_NAME],
        partTools: ['mutants', 'nextest'],
      }),
      ...mutationRun(RUST_TESTS_ANALYZER_NAME, ['tests', 'test-runtime']),
    },
    rustAnalyzer(RUST_DEPENDENCIES_ANALYZER_NAME, {
      reportedTools: RUST_DEPENDENCY_TOOLS,
      partTools: ['deny', 'machete'],
    }),
  ];
}
