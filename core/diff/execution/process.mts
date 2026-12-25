import { spawn } from 'node:child_process';
import {
  FORCE_KILL_DELAY_MS,
  signalChildProcess,
  trackChild,
  untrackChild,
} from './processes/children.mts';
import { openOutputFile } from '../../tooling/output-file/output-file.mts';
import { withoutHostCiOutputs } from '../../tooling/host-environment.mts';
import { type CrashLog, openCrashLog } from '../../../shared/engine/notices/crashes/crash-log.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { withCompileCache } from '../../../shared/processes/environment.mts';
import { withNodeHeap } from '../../../shared/processes/memory/node-heap.mts';
import { TASK_MEMORY_VARIABLE } from '../../../shared/processes/memory/available-memory.mts';
import { MEMORY_BROKER_VARIABLE } from '../../../shared/processes/memory/memory-lease.mts';
import {
  FITTED_ANALYZER_STDOUT_BYTES,
  MAX_ANALYZER_STDOUT_BYTES,
} from '../../../shared/report-output/fit-findings.mts';
import { type AnalyzerTask, taskLimitEnvironment } from './tasks.mts';
import { type AnalyzerReport, reportFromAnalyzerFile } from './report/analyzer-report.mts';
import { type RunningTask, startHostedTask } from './processes/host-pool.mts';
import { outputLimitError, stoppedError, timeoutError } from './report/task-errors.mts';

type OutputFile = {
  readonly file: string;
  readonly descriptor: number;
  readonly size: () => number;
  readonly read: (encoding: 'utf8', limit?: number) => unknown;
  readonly remove: () => void;
};

type OutputCollector = {
  readonly stderr: Buffer[];
  readonly collectStderr: (chunk: Buffer) => void;
  readonly exceeded: () => boolean;
  readonly stop: () => void;
};

type TaskController = {
  readonly terminate: (error: Error) => void;
  readonly finish: (operation: () => void) => void;
  readonly error: () => unknown;
  readonly recordError: (error: unknown) => void;
};

type ChildClose = {
  readonly failure: unknown;
  readonly status: unknown;
  readonly signal: unknown;
  readonly stdoutFile: OutputFile;
  readonly output: OutputCollector;
};

type Settle = {
  readonly resolve: (report: AnalyzerReport) => void;
  readonly reject: (error: unknown) => void;
};

const openOutput: (sharing: 'shared' | 'private') => OutputFile = openOutputFile;
const hostEnvironment: (environment: NodeJS.ProcessEnv) => NodeJS.ProcessEnv = withoutHostCiOutputs;

const MAX_ANALYZER_STDERR_BYTES = 128 * 1024 * 1024;

const OUTPUT_POLL_INTERVAL_MS = 100;

const HOSTED_TASK_MAX_MEGABYTES = 600;

function analyzerEnvironment(
  environment: NodeJS.ProcessEnv,
  task: AnalyzerTask,
  crashes: CrashLog,
): NodeJS.ProcessEnv {
  const base = hostEnvironment(withCompileCache(environment));
  return {
    ...(task.invocation.command === process.execPath
      ? withNodeHeap(base, { admittedMegabytes: task.memoryMegabytes ?? 0 })
      : base),
    ...taskLimitEnvironment(task, FITTED_ANALYZER_STDOUT_BYTES),
    ...crashes.environment,
    [TASK_MEMORY_VARIABLE]: String(task.admittedMegabytes ?? 0),
    ...(task.memoryLeases === undefined ? {} : { [MEMORY_BROKER_VARIABLE]: task.memoryLeases }),
  };
}

function settleClose(
  task: AnalyzerTask,
  { failure, status, signal, stdoutFile, output }: ChildClose,
  { resolve, reject }: Settle,
): void {
  const error = failure ?? (output.exceeded() ? outputLimitError(task) : undefined);
  if (error !== undefined) {
    reject(error);
    return;
  }
  try {
    resolve(
      reportFromAnalyzerFile(task, {
        status,
        signal,
        stdoutFile: {
          descriptor: stdoutFile.descriptor,
          read: (encoding, limit) => textOf(stdoutFile.read(encoding, limit)),
        },
        stderrText: Buffer.concat(output.stderr).toString('utf8'),
      }),
    );
  } catch (error) {
    reject(error);
  }
}

function spawnAnalyzer(
  task: AnalyzerTask,
  env: NodeJS.ProcessEnv,
  stdoutDescriptor: number,
): RunningTask {
  const child = spawn(task.invocation.command, task.invocation.args, {
    cwd: task.invocation.cwd,
    env,
    detached: process.platform !== 'win32',
    stdio: ['ignore', stdoutDescriptor, 'pipe'],
  });
  trackChild(child);
  return {
    events: child,
    stderr: {
      on: (event, listener) => child.stderr?.on(event, listener),
    },
    signal: (signal) => signalChildProcess(child, signal),
    release(): void {
      signalChildProcess(child, 'SIGKILL');
      untrackChild(child);
    },
  };
}

function isHosted(task: AnalyzerTask): boolean {
  return (
    task.invocation.launch === 'hosted' &&
    (task.ownProcessMegabytes ?? task.memoryMegabytes ?? 0) <= HOSTED_TASK_MAX_MEGABYTES
  );
}

export type TaskRunOptions = {
  readonly environment?: NodeJS.ProcessEnv;
  readonly signal?: AbortSignal | undefined;
};

function startTask(
  task: AnalyzerTask,
  stdoutFile: OutputFile,
  { environment, crashes }: { environment: NodeJS.ProcessEnv; crashes: CrashLog },
): RunningTask {
  const invocation = {
    ...task.invocation,
    env: analyzerEnvironment(task.invocation.env ?? environment, task, crashes),
  };
  return isHosted(task)
    ? startHostedTask(invocation, stdoutFile.file)
    : spawnAnalyzer(task, invocation.env, stdoutFile.descriptor);
}

function createOutputCollector(stdoutFile: OutputFile, onOverflow: () => void): OutputCollector {
  const stderr: Buffer[] = [];
  const state = { stderrBytes: 0 };
  function exceeded(): boolean {
    return (
      stdoutFile.size() > MAX_ANALYZER_STDOUT_BYTES || state.stderrBytes > MAX_ANALYZER_STDERR_BYTES
    );
  }
  function check(): void {
    if (exceeded()) {
      onOverflow();
    }
  }
  function collectStderr(chunk: Buffer): void {
    state.stderrBytes += chunk.length;
    if (exceeded()) {
      onOverflow();
      return;
    }
    stderr.push(chunk);
  }
  const poll = setInterval(check, OUTPUT_POLL_INTERVAL_MS);
  poll.unref();
  return {
    stderr,
    collectStderr,
    exceeded,
    stop(): void {
      clearInterval(poll);
    },
  };
}

function scheduleForceKill(run: RunningTask): NodeJS.Timeout {
  const timer = setTimeout(() => {
    run.signal('SIGKILL');
  }, FORCE_KILL_DELAY_MS);
  timer.unref();
  return timer;
}

const TERMINATION = 'termination';

function createTaskController(run: RunningTask, task: AnalyzerTask): TaskController {
  const errors = new Map<string, unknown>();
  const state: { forceKillTimeout: NodeJS.Timeout | undefined } = { forceKillTimeout: undefined };
  const timeout = setTimeout(() => {
    terminate(timeoutError(task));
  }, task.timeoutMs);
  function terminate(error: Error): void {
    if (errors.has(TERMINATION)) {
      return;
    }
    errors.set(TERMINATION, error);
    clearTimeout(timeout);
    run.signal('SIGTERM');
    state.forceKillTimeout = scheduleForceKill(run);
  }
  function finish(operation: () => void): void {
    clearTimeout(timeout);
    clearTimeout(state.forceKillTimeout);
    run.release();
    operation();
  }
  return {
    terminate,
    finish,
    error: () => errors.get(TERMINATION) ?? errors.get('child'),
    recordError(error: unknown): void {
      errors.set('child', error);
    },
  };
}

export async function executeAnalyzerTask(
  task: AnalyzerTask,
  options: TaskRunOptions = {},
): Promise<AnalyzerReport> {
  const stdoutFile = openOutput(isHosted(task) ? 'shared' : 'private');
  const crashes = openCrashLog();
  try {
    const report = await runAnalyzerChild(task, stdoutFile, { ...options, crashes });
    const crashed = crashes.findings(
      task.name,
      task.projectRoot ?? task.invocation.cwd ?? process.cwd(),
    );
    return crashed.length === 0
      ? report
      : { ...report, findings: [...report.findings, ...crashed] };
  } finally {
    stdoutFile.remove();
    crashes.remove();
  }
}

function runAnalyzerChild(
  task: AnalyzerTask,
  stdoutFile: OutputFile,
  {
    environment = process.env,
    signal: stopSignal,
    crashes,
  }: TaskRunOptions & { crashes: CrashLog },
): Promise<AnalyzerReport> {
  return new Promise((resolve, reject) => {
    const run = startTask(task, stdoutFile, { environment, crashes });
    const controller = createTaskController(run, task);
    function stop(): void {
      controller.terminate(stoppedError(task));
    }
    stopSignal?.addEventListener('abort', stop, { once: true });
    const output = createOutputCollector(stdoutFile, () => {
      controller.terminate(outputLimitError(task));
    });
    run.stderr?.on('data', output.collectStderr);
    run.events.on('error', (error: Error) => {
      controller.recordError(error);
    });
    run.events.once('close', (status: unknown, signal: unknown) => {
      controller.finish(() => {
        stopSignal?.removeEventListener('abort', stop);
        output.stop();
        settleClose(
          task,
          { failure: controller.error(), status, signal, stdoutFile, output },
          { resolve, reject },
        );
      });
    });
  });
}

export { FORCE_KILL_DELAY_MS } from './processes/children.mts';
