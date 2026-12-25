import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { SHARE_ENV } from 'node:worker_threads';
import { spawnSyncWithOutputFile } from '../../../../../core/tooling/output-file/output-file.mts';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { workerBridge } from '../../../../../shared/processes/workers/worker-bridge.mts';
import { removeQuietly } from '../../../../../shared/values/cleanup/remove-quietly.mts';
import { fieldOf, numberOr, textOf } from '../../../../../shared/values/readers.mts';
import type { JavaSpawn } from '../../../adapters/typed/java-values.mts';
import { toolHeapFlags } from '../../../maven/parallel/slots/tool-slots.mts';
import { probeJava } from '../../../maven/programs/probe/java-probe-cache.mts';
import {
  HOSTED_TOOLS,
  type HostConfig,
  type HostedTool,
  HOST_RELEASE,
  hostedTool,
  hostsDirectory,
  readHostConfig,
  socketFits,
} from '../config/host-config.mts';
import { hostEnvironment } from '../config/host-environment.config.mts';
import { stopHost, takeLease } from '../config/host-files.mts';
import { traceHosting } from '../config/host-trace.mts';
import { affordableSlots } from './host-eviction.mts';
import { inFreeSlot } from './host-polling.mts';
import type { ExchangeJob } from './host-exchange-worker.mts';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';

export type HostedRun = {
  readonly java?: string | undefined;
  readonly jvmArgs?: readonly string[] | undefined;
  readonly classpath?: readonly string[] | undefined;
  readonly mainClass?: string | undefined;
  readonly args: readonly string[];
  readonly cwd: string;
};

const bridge = workerBridge(
  checkoutModuleUrl(new URL('host-exchange-worker.mjs', import.meta.url)),
  { env: SHARE_ENV },
);
const KEY_LENGTH = 12;
const CONNECT_GRACE_MS = 60_000;
const DEFAULT_TIMEOUT_MS = 15 * 60 * 1000;
const CLASSPATH_SEPARATOR = '\u001f';
const VERSION = /version "(?:1\.)?(\d+)/u;
const PLAIN_OPTIONS = ['cwd', 'encoding', 'maxBuffer', 'timeout'];
const SIZING = /^-Xmx|^-XX:(?:Max|Initial|Min)RAMPercentage=/u;
const OTHERS_ACCESS = 0o077;
const PATH_PIECES = /[,=;:]/u;

function namesExistingRelativePath(piece: string, cwd: string): boolean {
  if (piece === '' || piece.startsWith('-') || path.isAbsolute(piece)) {
    return false;
  }
  const full = path.resolve(cwd, piece);
  if (!full.startsWith(`${path.resolve(cwd)}${path.sep}`)) {
    return true;
  }
  return existsSync(full);
}

export function hasRelativePath(args: readonly string[], cwd: string): boolean {
  return args.some((argument) =>
    argument.split(PATH_PIECES).some((piece) => namesExistingRelativePath(piece, cwd)),
  );
}

export function onlyPlainOptions(options: object, extra: readonly string[] = []): boolean {
  const allowed = new Set([...PLAIN_OPTIONS, ...extra]);
  return Object.entries(options).every(([name, value]) => value === undefined || allowed.has(name));
}

export function privateDirectory(dir: string): boolean {
  const found = statSync(dir, { throwIfNoEntry: false });
  return (
    found !== undefined &&
    found.isDirectory() &&
    found.uid === process.getuid?.() &&
    (found.mode & OTHERS_ACCESS) === 0
  );
}

function heapFlags(): string[] {
  const own = hostEnvironment().javaOptions.split(/\s+/u);
  return own.some((flag) => SIZING.test(flag)) ? [] : toolHeapFlags();
}

function supportsHost(java: string): boolean {
  const probed = probeJava(java, ['-version'], spawnSync);
  const feature = VERSION.exec(`${probed.stderr}${probed.stdout}`)?.[1];
  return feature !== undefined && Number(feature) >= HOST_RELEASE;
}

function nothing() {
  const value: unknown = JSON.parse('null');
  if (value !== null) {
    throw new TypeError('JSON null is not null');
  }
  return value;
}

function reply(
  stdout: string,
  stderr: string,
  fields: Partial<SpawnSyncReturns<string>>,
): SpawnSyncReturns<string> {
  const absent = nothing();
  return {
    pid: 0,
    output: [absent, stdout, stderr],
    stdout,
    stderr,
    status: absent,
    signal: absent,
    ...fields,
  };
}

function timedOut(command: string): SpawnSyncReturns<string> {
  const error = Object.assign(new Error(`spawnSync ${command} ETIMEDOUT`), { code: 'ETIMEDOUT' });
  return reply('', '', { signal: 'SIGTERM', error });
}

function outcomeReply(outcome: unknown, command: string): SpawnSyncReturns<string> | undefined {
  const kind = fieldOf(outcome, 'kind');
  if (kind === 'result') {
    return reply(textOf(fieldOf(outcome, 'stdout')), textOf(fieldOf(outcome, 'stderr')), {
      status: numberOr(fieldOf(outcome, 'status'), 1),
    });
  }
  if (kind === 'timeout') {
    return timedOut(command);
  }
  return kind === 'crashed'
    ? reply('', 'the shared tool JVM stopped while it ran the tool', { signal: 'SIGKILL' })
    : undefined;
}

type Exchanged = SpawnSyncReturns<string> | 'busy' | undefined;

function exchange(job: ExchangeJob, command: string): Exchanged {
  const lease = attempt(() => takeLease(job.dir, job.key));
  if (!lease.ok) {
    return undefined;
  }
  try {
    const answer = bridge.ask({ job }, job.timeoutMs + CONNECT_GRACE_MS);
    if (answer.kind === 'timeout') {
      stopHost(job.dir, job.key);
      return timedOut(command);
    }
    const outcome = fieldOf(fieldOf(answer, 'reply'), 'outcome');
    return fieldOf(outcome, 'reason') === 'busy' ? 'busy' : outcomeReply(outcome, command);
  } finally {
    removeQuietly(lease.value);
  }
}

export type Dispatch = {
  readonly java: string;
  readonly jvmArgs: readonly string[];
  readonly identity: readonly unknown[];
  readonly cwd: string;
  readonly request: readonly string[];
  readonly checked: readonly string[] | undefined;
  readonly timeout: number | undefined;
  readonly label: string;
  readonly waitWhenBusy: boolean;
  readonly pooled: boolean;
  readonly launchIn?: string | undefined;
};

function hostKey(job: Dispatch, slot: number): string {
  const parts = [job.java, job.jvmArgs, job.identity, hostEnvironment().javaOptionVariables];
  return createHash('sha256')
    .update(JSON.stringify(slot === 0 ? parts : [...parts, slot]))
    .digest('hex')
    .slice(0, KEY_LENGTH);
}

function hostable(job: Dispatch): boolean {
  if (!(path.isAbsolute(job.cwd) && supportsHost(job.java))) {
    return false;
  }
  if (job.checked !== undefined && hasRelativePath(job.checked, job.cwd)) {
    traceHosting('relative', job.label);
    return false;
  }
  return true;
}

type Target = { readonly dir: string; readonly config: HostConfig };

function targetOf(job: Dispatch): Target | undefined {
  const dir = hostsDirectory();
  const config = dir === undefined ? undefined : readHostConfig(dir);
  return dir !== undefined &&
    config !== undefined &&
    privateDirectory(dir) &&
    hostable(job) &&
    socketFits(dir, hostKey(job, 0))
    ? { dir, config }
    : undefined;
}

export function dispatchToHost(job: Dispatch): SpawnSyncReturns<string> | undefined {
  const target = targetOf(job);
  if (target === undefined) {
    return undefined;
  }
  const { dir, config } = target;
  const timeoutMs =
    typeof job.timeout === 'number' && job.timeout > 0 ? job.timeout : DEFAULT_TIMEOUT_MS;
  const launch = {
    java: job.java,
    jvmArgs: [...heapFlags(), ...job.jvmArgs],
    classpath: config.classpath,
    owner: config.owner,
    maxHosts: config.maxHosts,
    cwd: job.launchIn ?? dir,
  };
  const slots = job.pooled ? affordableSlots(config.maxHosts) : 1;
  const reply = inFreeSlot(slots, (slot, waits) =>
    exchange(
      {
        dir,
        key: hostKey(job, slot),
        launch,
        request: job.request,
        timeoutMs,
        waitWhenBusy: waits && (job.waitWhenBusy || job.pooled),
      },
      job.java,
    ),
  );
  traceHosting(reply === undefined ? 'fallback' : 'hosted', job.label);
  return reply;
}

function launchPlace(tool: HostedTool, cwd: string) {
  return tool.launchedInCwd
    ? { identity: [cwd], launchIn: cwd }
    : { identity: [], launchIn: undefined };
}

export function hostedRun(
  run: HostedRun,
  timeout?: number,
  allowed: Readonly<Record<string, HostedTool>> = HOSTED_TOOLS,
): SpawnSyncReturns<string> | undefined {
  const tool = hostedTool(run.mainClass, allowed);
  if (tool === undefined || run.java === undefined || run.mainClass === undefined) {
    return undefined;
  }
  const classpath = run.classpath ?? [];
  const place = launchPlace(tool, run.cwd);
  return dispatchToHost({
    java: run.java,
    jvmArgs: run.jvmArgs ?? [],
    identity: [tool.jvmSharedAs ?? classpath, tool.loader === 'fresh', ...place.identity],
    cwd: run.cwd,
    request: [
      'run',
      tool.loader,
      run.mainClass,
      run.cwd,
      classpath.join(CLASSPATH_SEPARATOR),
      ...run.args,
    ],
    checked: tool.paths === 'resolved' ? undefined : run.args,
    timeout,
    label: run.mainClass,
    waitWhenBusy: false,
    pooled: tool.pooled,
    launchIn: place.launchIn,
  });
}

export function hostedSpawnFor(
  run: HostedRun,
  plain: JavaSpawn = spawnSyncWithOutputFile,
): JavaSpawn | undefined {
  if (hostsDirectory() === undefined || hostedTool(run.mainClass) === undefined) {
    return undefined;
  }
  return (command, args, options) =>
    (onlyPlainOptions(options)
      ? hostedRun({ ...run, java: command }, options.timeout)
      : undefined) ?? plain(command, args, options);
}
