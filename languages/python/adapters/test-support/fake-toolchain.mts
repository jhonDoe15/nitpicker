import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { FakeSpawnOptions, FakeSpawnResult } from './typed/fake-call.mts';
import type { SpawnOptions, SpawnResult } from '../execution/typed/process-types.mts';
import { runFake } from './fake-tools/run-fake.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';

const fakeTools = path.join(import.meta.dirname, '../fixtures/fake-python-tools.mjs');
const FAKE_MARKER = '# nitpicker fake python tool';
const PYTHON = 'python';
const PYTHON3 = 'python3';
const TOOLS = [
  'ruff',
  'black',
  'coverage',
  'mypy',
  'pyright',
  'basedpyright',
  PYTHON,
  PYTHON3,
  'mutmut',
  'lint-imports',
];

const EXECUTABLE_MODE = 0o755;

function fakeName(tool: string): string {
  return tool.replace(PYTHON3, PYTHON);
}

function install(binDirectory: string, name: string, script: string): void {
  mkdirSync(binDirectory, { recursive: true });
  const target = insideFolder(binDirectory, name, 'fake tool');
  writeFileSync(target, `#!/bin/sh\n${script}\n`);
  chmodSync(target, EXECUTABLE_MODE);
}

export function installFakeToolchain(binDirectory: string, tools: readonly string[] = TOOLS): void {
  for (const tool of tools) {
    install(
      binDirectory,
      tool,
      `${FAKE_MARKER}\nexec "${process.execPath}" "${fakeTools}" ${fakeName(tool)} "$@"`,
    );
  }
}

export function installFakePoetry(binDirectory: string, environmentDirectory: string): void {
  install(binDirectory, 'poetry', `echo "${environmentDirectory}"`);
}

function isInstalledFake(command: string): boolean {
  return (
    path.dirname(command).endsWith(path.join('.venv', 'bin')) &&
    existsSync(command) &&
    readFileSync(command, 'utf8').includes(FAKE_MARKER)
  );
}

export function spawnFakeTools(
  command: string,
  args: readonly string[],
  options: FakeSpawnOptions,
): FakeSpawnResult {
  if (!isInstalledFake(command)) {
    return spawnSync(command, args, options);
  }
  const tool = fakeName(path.basename(command));
  const { status, stdout, stderr } = runFake({ tool, args, cwd: options.cwd, env: options.env });
  return { status, signal: undefined, stdout, stderr, error: undefined };
}

export function spawnFakeToolsAsText(
  command: string,
  args: readonly string[],
  options: SpawnOptions,
): SpawnResult {
  if (!isInstalledFake(command)) {
    return spawnSync(command, args, { ...options, encoding: 'utf8' });
  }
  const tool = fakeName(path.basename(command));
  return runFake({ tool, args, cwd: String(options.cwd), env: { ...options.env } });
}
