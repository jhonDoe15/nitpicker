import { spawnSync } from 'node:child_process';
import { diagnosticTail, minutesOf } from '../../../../shared/processes/process-failure.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import type { ProcessResult, Spawn, ToolContext } from '../go-types.mts';
import { withoutEngineLog } from '../../../../shared/engine/notices/crashes/crash-log.mts';

type RunOptions = {
  timeout?: number;
  env?: Environment;
  cwd?: string | undefined;
  input?: string | undefined;
};
type Failure = {
  command: readonly string[];
  result: ProcessResult;
  rule: string;
  timeoutMs?: number;
};

const MAX_OUTPUT_BYTES = 200 * 1024 * 1024;
const TOOL_TIMEOUT_MS = 25 * 60 * 1000;
export const ANY_STATUS = 'any';
const BUILD_FLAGS = '-buildvcs=false';
const GO_NOT_FOUND =
  'go was not found on the PATH: install Go (https://go.dev/dl/) or put its bin folder on the PATH';

function goFlags(context: ToolContext) {
  return [context.projectGoFlags ?? context.environment['GOFLAGS'], BUILD_FLAGS]
    .filter(Boolean)
    .join(' ');
}

function toolTimeoutMs(context: ToolContext) {
  return context.analyzerDeadlineMs ?? TOOL_TIMEOUT_MS;
}

export function execute(
  context: ToolContext,
  command: readonly string[],
  { timeout = toolTimeoutMs(context), env = {}, cwd, input }: RunOptions = {},
): ProcessResult {
  const [program = '', ...args] = command;
  const launch: Spawn = context.spawn ?? spawnSync;
  return launch(program, args, {
    cwd: cwd ?? context.projectRoot,
    ...(input === undefined ? {} : { input }),
    env: withoutEngineLog({ ...context.environment, GOFLAGS: goFlags(context), ...env }),
    encoding: 'utf8',
    maxBuffer: MAX_OUTPUT_BYTES,
    timeout,
  });
}

function accepts(accepted: typeof ANY_STATUS | readonly number[], status: ProcessResult['status']) {
  return accepted === ANY_STATUS || (typeof status === 'number' && accepted.includes(status));
}

export function run(
  context: ToolContext,
  command: readonly string[],
  {
    accepted = [0],
    rule,
    ...options
  }: RunOptions & {
    accepted?: typeof ANY_STATUS | readonly number[];
    rule: string;
  },
): ProcessResult {
  const timeoutMs = toolTimeoutMs(context);
  const result = execute(context, command, { timeout: timeoutMs, ...options });
  if (result.error !== undefined || !accepts(accepted, result.status)) {
    throw failure({ command, result, rule, timeoutMs });
  }
  return result;
}

export function failure({ command, result, rule, timeoutMs = TOOL_TIMEOUT_MS }: Failure): Error {
  return Object.assign(new Error(describeFailure({ command, result, timeoutMs })), { rule });
}

function describeStartFailure(
  error: NonNullable<ProcessResult['error']>,
  { program, label, timeoutMs }: { program: string; label: string; timeoutMs: number },
): string {
  if (error.code === 'ENOENT') {
    return program === 'go' ? GO_NOT_FOUND : `${program} was not found`;
  }
  if (error.code === 'ETIMEDOUT') {
    return `${label} timed out after ${minutesOf(timeoutMs)} minutes`;
  }
  return `${label} could not run: ${error.message}`;
}

function describeFailure({ command, result, timeoutMs }: Required<Omit<Failure, 'rule'>>): string {
  const [program = '', subcommand = '-'] = command;
  const label = subcommand.startsWith('-') ? program : `${program} ${subcommand}`;
  if (result.error !== undefined) {
    return describeStartFailure(result.error, { program, label, timeoutMs });
  }
  return `${label} exited ${String(result.status)}:\n${diagnosticTail(`${result.stdout ?? ''}\n${result.stderr ?? ''}`.trim())}`;
}
