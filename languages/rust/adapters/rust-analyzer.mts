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
  RUST_REPORTED_TOOLS,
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
  readonly timeoutMs: number;
  readonly createInvocation: (context: Invocation) => {
    command: string;
    args: string[];
    cwd: string;
  };
};

const ANALYZER_TIMEOUT_MS = 30 * 60 * 1000;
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

function probe(liveProjectRoot: string, args: readonly string[]): string {
  const result = spawnSync('cargo', args, {
    cwd: liveProjectRoot,
    encoding: 'utf8',
    timeout: PROBE_TIMEOUT_MS,
  });
  return result.status === 0 ? result.stdout.trim() : `cargo ${args[0] ?? ''} missing`;
}

function resolveRustVersion(liveProjectRoot: string): string {
  return [[], ['clippy'], ['fmt']]
    .map((tool) => probe(liveProjectRoot, [...tool, '--version']))
    .join(' ');
}

export function createRustAnalyzers(): RustAnalyzer[] {
  return [
    {
      name: RUST_ANALYZER_NAME,
      inputs: EXECUTION_INPUTS,
      version: 'unresolved',
      resolveVersion: resolveRustVersion,
      configurationHash: hashConfigurationFiles(packageRoot, {}, configurationFiles()),
      exclusions: [],
      reportedTools: RUST_REPORTED_TOOLS,
      timeoutMs: ANALYZER_TIMEOUT_MS,
      createInvocation: ({ projectRoot, toolRoot }) => ({
        command: process.execPath,
        args: [cliPath, RUST_ANALYZER_COMMAND, '--project-root', projectRoot],
        cwd: toolRoot,
      }),
    },
  ];
}
