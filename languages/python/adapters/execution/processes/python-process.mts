import {
  TROUBLESHOOTING_ANCHORS,
  withTroubleshooting,
} from '../../../../../shared/messages/troubleshooting.mts';
import { diagnosticTail, minutesOf } from '../../../../../shared/processes/process-failure.mts';
import { spawnSyncWithOutputFile } from '../../../../../core/tooling/output-file/output-file.mts';

import type {
  Accepted,
  ExecuteOptions,
  FailureDetails,
  ProcessContext,
  RunOptions,
  SpawnCall,
  SpawnFunction,
  SpawnResult,
} from '../typed/process-types.mts';
import { processEnvironment } from '../process-environment.config.mts';
import { withoutEngineLog } from '../../../../../shared/engine/notices/crashes/crash-log.mts';

type ToolRun = {
  readonly context: ProcessContext;
  readonly command: readonly string[];
  readonly options: RunOptions;
};

function isSpawn(value: unknown): value is SpawnFunction {
  return typeof value === 'function';
}

function spawnFunction(candidate: unknown): SpawnFunction {
  if (!isSpawn(candidate)) {
    throw new TypeError('spawnSyncWithOutputFile is not a function');
  }
  return candidate;
}

const spawnWithOutputFile: SpawnFunction = spawnFunction(spawnSyncWithOutputFile);

const MAX_OUTPUT_BYTES = 50 * 1024 * 1024;
const TOOL_TIMEOUT_MS = 25 * 60 * 1000;
export const VERSION_PATTERN = /\d+\.\d\S*/;

function toolTimeoutMs(context: Pick<ProcessContext, 'analyzerDeadlineMs'>): number {
  return context.analyzerDeadlineMs ?? TOOL_TIMEOUT_MS;
}

function spawnCall(
  context: ProcessContext,
  command: readonly string[],
  { timeout = toolTimeoutMs(context), env = {}, defaultEnv = {}, cwd }: ExecuteOptions,
): SpawnCall {
  const [tool = '', ...args] = command;
  const launch = context.launcher.launch(tool, args);
  return {
    command: launch.command,
    args: launch.args,
    options: {
      cwd: cwd ?? context.projectRoot,
      env: withoutEngineLog({
        ...defaultEnv,
        ...processEnvironment(),
        ...launch.env,
        ...context.env,
        ...env,
      }),
      encoding: 'utf8',
      maxBuffer: MAX_OUTPUT_BYTES,
      timeout,
    },
  };
}

function spawned(context: ProcessContext, { command, args, options }: SpawnCall): SpawnResult {
  const spawn = isSpawn(context.spawn) ? context.spawn : spawnWithOutputFile;
  return spawn(command, args, options);
}

export function execute(
  context: ProcessContext,
  command: readonly string[],
  options: ExecuteOptions = {},
): SpawnResult {
  return spawned(context, spawnCall(context, command, options));
}

export function probe(context: ProcessContext, command: readonly string[]): SpawnResult {
  const [tool = '', ...args] = command;
  const key = JSON.stringify([
    context.launcher.launch(tool, args),
    context.projectRoot,
    context.env,
  ]);
  const cache = context.probes ?? new Map<string, SpawnResult>();
  const cached = cache.get(key);
  if (cached !== undefined) {
    return cached;
  }
  const result = execute(context, command);
  cache.set(key, result);
  return result;
}

function isAccepted(accepted: Accepted, result: SpawnResult): boolean {
  return typeof accepted === 'function' ? accepted(result) : accepted.includes(result.status);
}

function toolCall(
  context: ProcessContext,
  command: readonly string[],
  { env, defaultEnv, cwd, timeoutMs }: RunOptions,
): SpawnCall {
  return spawnCall(context, command, { env, defaultEnv, cwd, timeout: timeoutMs });
}

function checked({ context, command, options }: ToolRun, result: SpawnResult): SpawnResult {
  const { accepted = [0], rule, timeoutMs, notFoundHint } = options;
  if (result.error !== undefined || !isAccepted(accepted, result)) {
    throw failure({ context, command, result, rule, timeoutMs, notFoundHint });
  }
  return result;
}

export function run(
  context: ProcessContext,
  command: readonly string[],
  options: RunOptions,
): SpawnResult {
  const call = toolCall(context, command, options);
  return checked({ context, command, options }, spawned(context, call));
}

export function begin(
  context: ProcessContext,
  command: readonly string[],
  options: RunOptions,
): () => SpawnResult {
  const call = toolCall(context, command, options);
  const pending = context.lane?.begin(call);
  return () => checked({ context, command, options }, pending?.() ?? spawned(context, call));
}

export function failure({
  context,
  command,
  result,
  rule,
  timeoutMs,
  notFoundHint = '',
}: FailureDetails): Error {
  return Object.assign(
    new Error(describeFailure({ context, command, result, timeoutMs, notFoundHint })),
    { rule },
  );
}

function describeFailure({
  context,
  command,
  result,
  timeoutMs = toolTimeoutMs(context),
  notFoundHint = '',
}: FailureDetails): string {
  const [tool = '', subcommand = '-'] = command;
  const label = subcommand.startsWith('-') ? tool : `${tool} ${subcommand}`;
  const where = `the ${context.launcher.description} environment`;
  if (result.error?.code === 'ENOENT') {
    return withTroubleshooting(
      `${tool} was not found in ${where}: install it there (for example as a dev dependency), or set "python.environment" to the environment that has it${notFoundHint}`,
      TROUBLESHOOTING_ANCHORS.pythonToolMissing,
    );
  }
  if (result.error?.code === 'ETIMEDOUT') {
    return withTroubleshooting(
      `${label} timed out after ${minutesOf(timeoutMs)} minutes in ${where}`,
      TROUBLESHOOTING_ANCHORS.analyzerTimeout,
    );
  }
  if (result.error !== undefined) {
    return `${label} could not run in ${where}: ${String(result.error.message)}`;
  }
  const tail = diagnosticTail(`${result.stdout}\n${result.stderr}`.trim());
  return `${label} exited ${String(result.status)} in ${where}:\n${tail}`;
}

export function probeVersion(context: ProcessContext, command: readonly string[]): string {
  const result = probe(context, command);
  if (result.error !== undefined || result.status !== 0) {
    return 'missing';
  }
  return VERSION_PATTERN.exec(result.stdout)?.[0] ?? 'unknown';
}
