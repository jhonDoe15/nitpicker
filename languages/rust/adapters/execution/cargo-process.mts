import { spawnSync } from 'node:child_process';
import type { ProcessResult, RustContext, Spawn } from '../rust-types.mts';

type RunOptions = {
  readonly accepted?: readonly number[];
  readonly rule: string;
  readonly cwd?: string | undefined;
  readonly input?: string | undefined;
};

const MAX_OUTPUT_BYTES = 512 * 1024 * 1024;
const MILLISECONDS_PER_MINUTE = 60000;
const MESSAGE_TAIL_LENGTH = 3000;
const CARGO_NOT_FOUND = [
  'cargo was not found on the PATH: install the Rust toolchain the project pins',
  '(https://rustup.rs) or put its bin folder on the PATH',
].join(' ');
const MISSING_COMPONENT = /no such command|not installed/iu;
const COMPONENT_HINTS: Readonly<Record<string, string>> = {
  clippy: 'rustup component add clippy',
  fmt: 'rustup component add rustfmt',
};

function launch(context: RustContext): Spawn {
  return context.spawn ?? spawnSync;
}

export function execute(
  context: RustContext,
  command: readonly string[],
  { cwd, input }: Pick<RunOptions, 'cwd' | 'input'> = {},
): ProcessResult {
  const [program = '', ...args] = command;
  return launch(context)(program, args, {
    cwd: cwd ?? context.projectRoot,
    ...(input === undefined ? {} : { input }),
    env: {
      ...context.environment,
      CARGO_TARGET_DIR: context.targetDirectory,
      CARGO_TERM_COLOR: 'never',
    },
    encoding: 'utf8',
    maxBuffer: MAX_OUTPUT_BYTES,
    timeout: context.timeoutMs,
  });
}

function outputTail({ stdout, stderr }: ProcessResult): string {
  const output = [stdout, stderr].join('\n').trim();
  if (output === '') {
    return 'no diagnostic output';
  }
  return output.length > MESSAGE_TAIL_LENGTH ? `...${output.slice(-MESSAGE_TAIL_LENGTH)}` : output;
}

function missingComponent(command: readonly string[], result: ProcessResult): string | undefined {
  const [, subcommand = ''] = command;
  const hint = COMPONENT_HINTS[subcommand];
  return hint !== undefined && MISSING_COMPONENT.test(result.stderr)
    ? `cargo ${subcommand} is not installed for this toolchain: run \`${hint}\``
    : undefined;
}

function labelOf([program = '', subcommand = '']: readonly string[]): string {
  return subcommand === '' || subcommand.startsWith('-') ? program : `${program} ${subcommand}`;
}

function spawnErrorMessage(
  context: RustContext,
  command: readonly string[],
  error: NonNullable<ProcessResult['error']>,
): string {
  const [program = ''] = command;
  if (error.code === 'ENOENT') {
    return program === 'cargo' ? CARGO_NOT_FOUND : `${program} was not found`;
  }
  if (error.code === 'ETIMEDOUT') {
    const minutes = String(context.timeoutMs / MILLISECONDS_PER_MINUTE);
    return `${labelOf(command)} timed out after ${minutes} minutes`;
  }
  return [`${labelOf(command)} could not run:`, error.message].join(' ');
}

function describeFailure(
  context: RustContext,
  command: readonly string[],
  result: ProcessResult,
): string {
  if (result.error !== undefined) {
    return spawnErrorMessage(context, command, result.error);
  }
  return (
    missingComponent(command, result) ??
    `${labelOf(command)} exited ${String(result.status)}:\n${outputTail(result)}`
  );
}

export function failure(
  context: RustContext,
  { command, result, rule }: { command: readonly string[]; result: ProcessResult; rule: string },
): Error {
  return Object.assign(new Error(describeFailure(context, command, result)), { rule });
}

export function run(
  context: RustContext,
  command: readonly string[],
  { accepted = [0], rule, ...options }: RunOptions,
): ProcessResult {
  const result = execute(context, command, options);
  const status = result.status;
  if (result.error !== undefined || typeof status !== 'number' || !accepted.includes(status)) {
    throw failure(context, { command, result, rule });
  }
  return result;
}
