import { spawnSync } from 'node:child_process';
import { readdirSync } from 'node:fs';
import path from 'node:path';
import { hashConfigurationFiles } from '../../../shared/input-sets/configuration-hash.mts';
import { EXECUTION_INPUTS } from '../../../shared/input-sets/inputs.mts';
import { PROBE_TIMEOUT_MS } from '../../../shared/processes/deadlines.mts';
import { checkoutModulePath } from '../../../shared/paths/checkout-module.mts';
import { importClosure } from '../../../shared/import-closure.mts';
import {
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

type Invocation = { projectRoot: string; toolRoot: string };

export type RustAnalyzer = {
  readonly name: string;
  readonly inputs: { readonly scope: string };
  readonly version: string;
  readonly resolveVersion: (liveProjectRoot: string) => string;
  readonly configurationHash: string;
  readonly exclusions: string[];
  readonly reportedTools: readonly string[];
  readonly switchableParts: readonly string[];
  readonly dependencies?: readonly string[];
  readonly toleratedDependencyErrors?: readonly string[];
  readonly shardWeight?: number;
  readonly timeoutMs: number;
  readonly createInvocation: (context: Invocation) => {
    command: string;
    args: string[];
    cwd: string;
  };
};

const ANALYZER_TIMEOUT_MS = 30 * 60 * 1000;
const MUTATION_TIMEOUT_MS = 70 * 60 * 1000;
const MUTATION_SHARD_WEIGHT = 90;
const packageRoot = path.resolve(import.meta.dirname, '../../..');
const rustRoot = path.join(packageRoot, 'languages/rust');
const cliPath = checkoutModulePath(path.join(packageRoot, 'core/cli.mjs'));
const runnerPath = checkoutModulePath(path.join(import.meta.dirname, 'rust-runner.mjs'));
const TEST_FILE = /\.test\.m[jt]s$/u;
const TEST_ONLY_FOLDERS = new Set(['fixtures', 'test-support']);

function rustResourceFiles(): string[] {
  return readdirSync(rustRoot, { recursive: true, encoding: 'utf8' })
    .filter((file) => path.extname(file) !== '' && !TEST_FILE.test(file))
    .filter((file) => !file.split(path.sep).some((folder) => TEST_ONLY_FOLDERS.has(folder)))
    .map((file) => path.relative(packageRoot, path.join(rustRoot, file)));
}

function configurationFiles(): string[] {
  const entry = path.relative(packageRoot, runnerPath);
  const imported: readonly string[] = [...importClosure([entry], packageRoot).keys()];
  return [...new Set([...rustResourceFiles(), ...imported])].toSorted();
}

function probe(liveProjectRoot: string, tool: readonly string[]): string {
  const result = spawnSync('cargo', [...tool, '--version'], {
    cwd: liveProjectRoot,
    encoding: 'utf8',
    timeout: PROBE_TIMEOUT_MS,
  });
  return result.status === 0 ? result.stdout.trim() : ['cargo', ...tool, 'missing'].join(' ');
}

function resolveVersion(partTools: readonly string[]) {
  const own = partTools.map((tool) => [tool]);
  return (liveProjectRoot: string) =>
    [[], ['clippy'], ['fmt'], ...own].map((tool) => probe(liveProjectRoot, tool)).join(' ');
}

function rustAnalyzer(
  name: string,
  {
    reportedTools,
    partTools,
    timeoutMs = ANALYZER_TIMEOUT_MS,
  }: { reportedTools: readonly string[]; partTools: readonly string[]; timeoutMs?: number },
): RustAnalyzer {
  return {
    name,
    inputs: EXECUTION_INPUTS,
    version: 'unresolved',
    resolveVersion: resolveVersion(partTools),
    configurationHash: hashConfigurationFiles(packageRoot, { part: name }, configurationFiles()),
    exclusions: [],
    reportedTools,
    switchableParts: [RUST_BUILD_PART],
    timeoutMs,
    createInvocation: ({ projectRoot, toolRoot }) => ({
      command: process.execPath,
      args: [
        cliPath,
        RUST_ANALYZER_COMMAND,
        '--project-root',
        projectRoot,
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
    rustAnalyzer(RUST_ANALYZER_NAME, { reportedTools: RUST_REPORTED_TOOLS, partTools: [] }),
    rustAnalyzer(RUST_TESTS_ANALYZER_NAME, {
      reportedTools: RUST_TEST_TOOLS,
      partTools: ['llvm-cov', 'nextest'],
    }),
    {
      ...rustAnalyzer(RUST_MUTATION_ANALYZER_NAME, {
        reportedTools: [RUST_MUTATION_ANALYZER_NAME],
        partTools: ['mutants', 'nextest'],
        timeoutMs: MUTATION_TIMEOUT_MS,
      }),
      dependencies: [RUST_TESTS_ANALYZER_NAME],
      toleratedDependencyErrors: ['tests', 'test-runtime'],
      shardWeight: MUTATION_SHARD_WEIGHT,
    },
    rustAnalyzer(RUST_DEPENDENCIES_ANALYZER_NAME, {
      reportedTools: RUST_DEPENDENCY_TOOLS,
      partTools: ['deny', 'machete'],
    }),
  ];
}
