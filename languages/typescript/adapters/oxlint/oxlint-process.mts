import { type SpawnSyncReturns, spawn } from 'node:child_process';
import { toolBinaryPath } from '../typed/tooling.mts';
import { createRequire } from 'node:module';
import path from 'node:path';
import { CONFIG_FILE_NAME } from '../../../../shared/config.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingError,
  withTroubleshooting,
} from '../../../../shared/messages/troubleshooting.mts';
import { spawnSyncWithOutputFile } from '../../../../core/tooling/output-file/output-file.mts';
import { INCOMPATIBLE_MARKER } from '../lint-engine/compatibility/incompatible-package.mts';
import { parseJson } from '../../../../shared/values/readers.mts';
import { type Environment, withCompileCache } from '../../../../shared/processes/environment.mts';
import {
  describeProcessEnd,
  failureDetail,
} from '../../../../shared/processes/process-failure.mts';
import {
  RUN_ALONE_STATUS,
  runOnRunHost,
} from '../../../../shared/processes/run-hosts/run-host-client.mts';

type Status = SpawnSyncReturns<string>['status'];

export type CollectedRun = {
  readonly status: Status;
  readonly signal: NodeJS.Signals | undefined;
  readonly error: (Error & { readonly code?: unknown }) | undefined;
  readonly stdout: string;
  readonly stderr: string;
};

type JsonRun = {
  readonly cwd: string;
  readonly env: Environment | undefined;
  readonly context: string;
  readonly timeoutMs: number | undefined;
  readonly acceptedStatuses?: readonly Status[];
  readonly host?: typeof runOnRunHost;
  readonly onFirstOutput?: ((start: string) => void) | undefined;
};

type CollectedOutput = {
  readonly stdout: Buffer[];
  readonly stderr: Buffer[];
  collect(chunks: Buffer[]): (chunk: Buffer) => void;
};

const MAX_OUTPUT_BYTES = 200 * 1024 * 1024;
const MAX_INVALID_OUTPUT_CHARACTERS = 2000;
const ENGINE_HINT =
  'Set "tools": { "eslint": { "engine": "eslint" } } in nitpicker.config.json to lint with ESLint instead.';

export function oxlintBinary(): string {
  return toolBinaryPath('oxlint', { bin: 'bin/oxlint' });
}

export function tsgolintBinary(): string {
  const packageRoot = path.dirname(toolBinaryPath('oxlint-tsgolint', { bin: 'package.json' }));
  const executable = process.platform === 'win32' ? 'tsgolint.exe' : 'tsgolint';
  const platformPackage = `@oxlint-tsgolint/${process.platform}-${process.arch}`;
  try {
    return createRequire(path.join(packageRoot, 'package.json')).resolve(
      `${platformPackage}/${executable}`,
    );
  } catch (error) {
    throw troubleshootingError(
      `The type-aware lint rules need ${platformPackage}, which is not installed. ${ENGINE_HINT}`,
      TROUBLESHOOTING_ANCHORS.engineUnavailable,
      { cause: error },
    );
  }
}

export function withEngineHint(detail: string): string {
  if (detail.includes(INCOMPATIBLE_MARKER)) {
    return detail;
  }
  return detail.includes(CONFIG_FILE_NAME)
    ? detail
    : withTroubleshooting(`${detail}\n${ENGINE_HINT}`, TROUBLESHOOTING_ANCHORS.engineUnavailable);
}

export function spawnJson(
  argumentList: readonly string[],
  { cwd, env, context, timeoutMs, acceptedStatuses = [0] }: JsonRun,
): unknown {
  const result = spawnSyncWithOutputFile(process.execPath, argumentList, {
    cwd,
    env: withCompileCache(env),
    encoding: 'utf8',
    maxBuffer: MAX_OUTPUT_BYTES,
    timeout: timeoutMs,
  });
  return parsedReport(result, { context, acceptedStatuses });
}

export async function spawnJsonAsync(
  argumentList: readonly string[],
  { cwd, env, context, timeoutMs, acceptedStatuses = [0], onFirstOutput }: JsonRun,
): Promise<unknown> {
  const result = await spawnCollected(process.execPath, argumentList, {
    cwd,
    env: withCompileCache(env),
    maxBuffer: MAX_OUTPUT_BYTES,
    timeoutMs,
    onFirstOutput,
  });
  return parsedReport(result, { context, acceptedStatuses });
}

const NO_LIMIT_MS = 24 * 60 * 60 * 1000;

/**
 * Runs a hostable script on one of the run's shared hosts and parses its JSON output, or runs it in a process of
 * its own when the run has no hosts or the script asks for one. Only such a process tells `onFirstOutput` how its
 * output starts before all of it is there.
 */
export async function hostedJson(argumentList: readonly string[], run: JsonRun): Promise<unknown> {
  const [script = '', ...args] = argumentList;
  const answer = await (run.host ?? runOnRunHost)({
    script,
    args,
    cwd: run.cwd,
    env: withCompileCache(run.env),
    timeoutMs: run.timeoutMs ?? NO_LIMIT_MS,
  });
  if (answer === undefined || answer.status === RUN_ALONE_STATUS) {
    return spawnJsonAsync(argumentList, run);
  }
  if (answer.status === undefined) {
    const ending = answer.signal === undefined ? '' : ` (${answer.signal})`;
    throw new Error(`${run.context} failed on the run's host${ending}: ${answer.stderr.trim()}`);
  }
  return parsedReport(
    { status: answer.status, signal: answer.signal, stdout: answer.stdout, stderr: answer.stderr },
    { context: run.context, acceptedStatuses: run.acceptedStatuses ?? [0] },
  );
}

export function spawnCollected(
  command: string,
  argumentList: readonly string[],
  {
    cwd,
    env,
    maxBuffer,
    timeoutMs,
    onFirstOutput,
  }: {
    readonly cwd: string;
    readonly env: Environment;
    readonly maxBuffer: number;
    readonly timeoutMs: number | undefined;
    readonly onFirstOutput?: ((start: string) => void) | undefined;
  },
): Promise<CollectedRun> {
  return new Promise((resolve) => {
    const child = spawn(command, argumentList, { cwd, env, stdio: ['ignore', 'pipe', 'pipe'] });
    const failures: (Error & { readonly code?: unknown })[] = [];
    function stop(code: string): void {
      if (child.killed) {
        return;
      }
      failures.push(Object.assign(new Error(`spawn ${command} ${code}`), { code }));
      child.kill('SIGTERM');
    }
    const output = outputCollector(maxBuffer, () => {
      stop('ENOBUFS');
    });
    const timer = deadline(timeoutMs, () => {
      stop('ETIMEDOUT');
    });
    child.stdout.on('data', output.collect(output.stdout));
    child.stderr.on('data', output.collect(output.stderr));
    child.stdout.once('data', (start: Buffer) => onFirstOutput?.(start.toString('utf8')));
    child.on('error', (error) => {
      failures.push(error);
    });
    child.on('close', (status, signal) => {
      clearTimeout(timer);
      resolve({
        status,
        signal: signal ?? undefined,
        error: failures[0],
        stdout: Buffer.concat(output.stdout).toString('utf8'),
        stderr: Buffer.concat(output.stderr).toString('utf8'),
      });
    });
  });
}

function deadline(
  timeoutMs: number | undefined,
  onTimeout: () => void,
): NodeJS.Timeout | undefined {
  return timeoutMs === undefined
    ? undefined
    : setTimeout(() => {
        onTimeout();
      }, timeoutMs);
}

function outputCollector(maxBuffer: number, onOverflow: () => void): CollectedOutput {
  const stdout: Buffer[] = [];
  const stderr: Buffer[] = [];
  function collect(chunks: Buffer[]): (chunk: Buffer) => void {
    let bytes = 0;
    return (chunk) => {
      bytes += chunk.length;
      if (bytes > maxBuffer) {
        onOverflow();
      } else {
        chunks.push(chunk);
      }
    };
  }
  return { stdout, stderr, collect };
}

function parsedReport(
  result: Pick<CollectedRun, 'status' | 'stdout' | 'stderr'> & {
    readonly signal?: SpawnSyncReturns<string>['signal'] | undefined;
    readonly error?: Error | undefined;
  },
  {
    context,
    acceptedStatuses,
  }: { readonly context: string; readonly acceptedStatuses: readonly Status[] },
): unknown {
  if (result.error !== undefined) {
    throw new Error(`${context} failed: ${result.error.message}`, { cause: result.error });
  }
  if (!acceptedStatuses.includes(result.status)) {
    const detail = failureDetail(result) || 'no diagnostic output';
    throw new Error(
      describeProcessEnd(context, result, {
        detail: typeof result.signal === 'string' ? detail : withEngineHint(detail),
      }),
    );
  }
  try {
    return parseJson(result.stdout);
  } catch (error) {
    const detail = (result.stderr.trim() || result.stdout).slice(0, MAX_INVALID_OUTPUT_CHARACTERS);
    throw new Error(`${context} did not produce valid JSON: ${detail}`, { cause: error });
  }
}
