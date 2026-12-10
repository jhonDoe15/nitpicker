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
  const hint = COMPONENT_HINTS[command[1] ?? ''];
  return hint !== undefined && MISSING_COMPONENT.test(result.stderr)
    ? `cargo ${command[1] ?? ''} is not installed for this toolchain: run \`${hint}\``
    : undefined;
}

function describeFailure(
  context: RustContext,
  command: readonly string[],
  result: ProcessResult,
): string {
  const [program = '', subcommand = ''] = command;
  const label =
    subcommand === '' || subcommand.startsWith('-') ? program : `${program} ${subcommand}`;
  if (result.error !== undefined && 'code' in result.error && result.error.code === 'ENOENT') {
    return program === 'cargo' ? CARGO_NOT_FOUND : `${program} was not found`;
  }
  if (result.error !== undefined && 'code' in result.error && result.error.code === 'ETIMEDOUT') {
    const minutes = String(context.timeoutMs / MILLISECONDS_PER_MINUTE);
    return `${label} timed out after ${minutes} minutes`;
  }
  if (result.error !== undefined) {
    return `${label} could not run: ${result.error.message}`;
  }
  return (
    missingComponent(command, result) ??
    `${label} exited ${String(result.status)}:\n${outputTail(result)}`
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
