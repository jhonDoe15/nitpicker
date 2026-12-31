import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { createWeightedSemaphore } from '../../../diff/execution/capacity.mts';
import { startMemoryBroker } from '../../../diff/execution/memory/memory-broker.mts';
import { runMemoryMegabytes } from '../../../../shared/processes/memory/available-memory.mts';
import { PROJECT_CORES_ENVIRONMENT } from '../../../../shared/processes/machine-capacity.mts';
import { startChecksSession } from '../../../../shared/engine/checks-session/checks-session.mts';
import { startTypedServer } from '../../../../shared/engine/typed-server/typed-server.mts';
import { untilShutdown } from '../../../diff/execution/scheduler/stopping.mts';
import { startRunHosts } from './run-hosts/run-hosts.mts';
import { withProcessPackage } from '../../../../shared/processes/process-log/process-log.mts';
import { importScansEnvironment } from '../../../../shared/engine/import-scans/import-scans-folder.mts';
import { ambientFilesEnvironment } from '../../../../shared/engine/ambient-files/ambient-files-folder.mts';
import { siblingImportsEnvironment } from '../../../../shared/processes/sibling-imports/sibling-imports-folder.mts';
import { capacityOf, packageChecksOf, type Capacity } from './capacity.mts';
import { projectHeading } from '../../report/console.mts';
import { outcomeOf } from '../../report/outcome.mts';
import type { Finished, Launch, ProjectJob } from './launch.mts';
import { startWorkerPool, type WorkerPool } from './workers/worker-pool.mts';
import {
  clearReports,
  failedOutcome,
  runRowsInTurn,
  type RunContext,
  type SelectedRun,
  selectedRunOf,
} from './project-rows.mts';
import { asError } from '../../../../shared/values/readers.mts';
import type { MonorepoCli, ProjectOutcome, ProjectRow } from '../../project-types.mts';

const WORKER_SCRIPT = fileURLToPath(
  checkoutModuleUrl(new URL('../../../project-worker.mjs', import.meta.url)),
);

type InOrder = (index: number, write: () => void) => void;

function inOrder(): InOrder {
  const waiting = new Map<number, () => void>();
  let next = 0;
  function flush(): void {
    const ready = [...waiting.keys()].toSorted((left, right) => left - right);
    for (const index of ready) {
      const write = waiting.get(index);
      if (index !== next || write === undefined) {
        return;
      }
      waiting.delete(index);
      next += 1;
      write();
    }
  }
  return (index, write) => {
    waiting.set(index, write);
    flush();
  };
}

function isSet(value: string | undefined): boolean {
  return (value ?? '') !== '';
}

export function colorEnvironment(
  cli: Pick<MonorepoCli, 'environment' | 'stdout'>,
): NodeJS.ProcessEnv {
  const { environment } = cli;
  const terminal = 'isTTY' in cli.stdout && cli.stdout.isTTY === true;
  const decided = isSet(environment['NO_COLOR']) || isSet(environment['FORCE_COLOR']);
  return terminal && !decided ? { ...environment, FORCE_COLOR: '1' } : environment;
}

function withJobEnvironment(context: RunContext, added: NodeJS.ProcessEnv): RunContext {
  const { cli } = context;
  return { ...context, cli: { ...cli, environment: { ...cli.environment, ...added } } };
}

function jobOf(
  context: RunContext,
  run: SelectedRun,
  { label, resultFile }: { readonly label: string; readonly resultFile: string },
): ProjectJob {
  const { cli } = context;
  return {
    input: {
      arguments_: cli.arguments_,
      environment: withProcessPackage(cli.environment, label),
      interactive: cli.interactive,
      workingDirectory: cli.workingDirectory,
    },
    indexFile: cli.indexFile,
    scope: cli.scope,
    options: { ...cli.options, ...run.extras.options, outputRoot: run.reportRoot },
    extraCli: run.extras.cli,
    resultFile,
  };
}

function writeFinished(row: ProjectRow, context: RunContext, finished: Finished): void {
  const { cli } = context;
  cli.stdout.write(`${projectHeading(row.project)}${finished.stdout}`);
  cli.stderr.write(finished.stderr);
  if (finished.error !== undefined) {
    cli.stderr.write(`nitpicker failed in ${row.project.path}: ${finished.error}\n`);
  }
}

function outcomeOfFinished(row: ProjectRow, run: SelectedRun, finished: Finished): ProjectOutcome {
  return finished.error === undefined
    ? outcomeOf({ exitCode: finished.exitCode, reportRoot: run.reportRoot, error: undefined })
    : failedOutcome(row.project, run.reportRoot, finished.error);
}

type Pool = {
  readonly context: RunContext;
  readonly acquire: (row: ProjectRow) => Promise<() => void>;
  readonly ordered: InOrder;
  readonly resultsRoot: string;
  readonly workers: WorkerPool;
};

async function launchPooled(pool: Pool, row: ProjectRow, launch: Launch): Promise<Finished> {
  const release = await pool.acquire(row);
  try {
    pool.context.cli.progress.write(`nitpicker: [${launch.label}] started\n`);
    return await pool.workers.run(launch);
  } finally {
    release();
  }
}

async function runInPool(row: ProjectRow, index: number, pool: Pool): Promise<ProjectRow> {
  const { context, ordered } = pool;
  const run = selectedRunOf(row, context);
  clearReports(run.reportRoot);
  if (!row.selection.selected) {
    ordered(index, () => undefined);
    return row;
  }
  const finished = await launchPooled(pool, row, {
    label: row.project.path,
    job: jobOf(context, run, {
      label: row.project.path,
      resultFile: path.join(pool.resultsRoot, `${String(index)}.json`),
    }),
  });
  const outcome = outcomeOfFinished(row, run, finished);
  ordered(index, () => {
    writeFinished(row, context, finished);
  });
  return { ...row, outcome };
}

async function allRowsRun(rows: readonly ProjectRow[], pool: Pool): Promise<readonly ProjectRow[]> {
  const settled = await Promise.allSettled(rows.map((row, index) => runInPool(row, index, pool)));
  const finished: ProjectRow[] = [];
  for (const result of settled) {
    if (result.status === 'rejected') {
      throw asError(result.reason);
    }
    finished.push(result.value);
  }
  return finished;
}

type Parallel = {
  readonly context: RunContext;
  readonly capacity: Capacity;
  readonly stop: AbortSignal;
};

async function runRowsInParallel(
  rows: readonly ProjectRow[],
  { context, capacity, stop }: Parallel,
): Promise<readonly ProjectRow[]> {
  const checks = packageChecksOf(rows, capacity, context.cli);
  const semaphore = createWeightedSemaphore(capacity.slots);
  const resultsRoot = await mkdtemp(path.join(tmpdir(), 'nitpicker-projects-'));
  const broker = await startMemoryBroker(runMemoryMegabytes());
  const typedServer = await startTypedServer(context.cli.environment, {
    memory: broker.resident,
  });
  const runHosts = await startRunHosts(context.cli.environment, {
    memory: broker.idle,
    workers: capacity.slots,
    checks,
  });
  const checksSession = context.cli.options.fix
    ? undefined
    : startChecksSession({ ...context.cli.environment, ...PROJECT_CORES_ENVIRONMENT });
  const jobEnvironment = {
    ...PROJECT_CORES_ENVIRONMENT,
    ...checksSession?.environment,
    ...typedServer.environment,
    ...runHosts.environment,
  };
  const pool: Pool = {
    context: withJobEnvironment(context, jobEnvironment),
    acquire: (row) => semaphore.acquire(capacity.weightOf(row)),
    ordered: inOrder(),
    resultsRoot,
    workers: startWorkerPool({
      workerScript: context.cli.projectWorker ?? WORKER_SCRIPT,
      environment: {
        ...colorEnvironment(context.cli),
        ...broker.environment,
        ...jobEnvironment,
        ...importScansEnvironment(resultsRoot),
        ...ambientFilesEnvironment(resultsRoot),
        ...siblingImportsEnvironment(resultsRoot),
      },
      progress: context.cli.progress,
    }),
  };
  stop.addEventListener('abort', pool.workers.stop, { once: true });
  try {
    return await allRowsRun(rows, pool);
  } finally {
    await pool.workers.close();
    await runHosts.close();
    checksSession?.close();
    await typedServer.close();
    await broker.close();
    await rm(resultsRoot, { recursive: true, force: true });
  }
}

export function runRows(
  rows: readonly ProjectRow[],
  context: RunContext,
): Promise<readonly ProjectRow[]> {
  const capacity = capacityOf(rows, context.cli);
  return capacity.slots > 1
    ? untilShutdown((stop) => runRowsInParallel(rows, { context, capacity, stop }))
    : runRowsInTurn(rows, context);
}
