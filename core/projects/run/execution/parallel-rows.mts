import { mkdtemp, rm } from 'node:fs/promises';
import { availableParallelism, tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { createWeightedSemaphore } from '../../../diff/execution/capacity.mts';
import { startMemoryBroker } from '../../../diff/execution/memory/memory-broker.mts';
import { admissionMemoryMegabytes } from '../../../../shared/processes/memory/node-heap.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';
import { startTypedServer } from '../../../../shared/engine/typed-server/typed-server.mts';
import { untilShutdown } from '../../../diff/execution/scheduler/stopping.mts';
import { startRunHosts } from './run-hosts/run-hosts.mts';
import { withProcessPackage } from '../../../../shared/processes/process-log/process-log.mts';
import { importScansEnvironment } from '../../../../shared/engine/import-scans/import-scans-folder.mts';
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
import type { MonorepoCli, ProjectOutcome, ProjectRow } from '../../project-types.mts';

const CPUS_PER_PROJECT = 4;
const SMALL_PROJECT_FILES = 100;
const MEDIUM_PROJECT_FILES = 500;
const projectFiles: (root: string) => readonly string[] = projectFilePaths;
const WORKER_SCRIPT = fileURLToPath(
  checkoutModuleUrl(new URL('../../../project-worker.mjs', import.meta.url)),
);

type InOrder = (index: number, write: () => void) => void;

type Capacity = { readonly slots: number; readonly weightOf: (row: ProjectRow) => number };

function sizedWeight(row: ProjectRow, slots: number): number {
  const files = projectFiles(row.project.absolute).length;
  if (files <= SMALL_PROJECT_FILES) {
    return 1;
  }
  return Math.min(slots, files <= MEDIUM_PROJECT_FILES ? 2 : CPUS_PER_PROJECT);
}

function capacityOf(rows: readonly ProjectRow[], cli: MonorepoCli): Capacity {
  const selected = rows.filter(({ selection }) => selection.selected);
  const inProcess = cli.analyzers !== undefined && cli.projectWorker === undefined;
  if (inProcess || selected.length < 2) {
    return { slots: 1, weightOf: () => 1 };
  }
  if (cli.options.jobs !== undefined) {
    return { slots: Math.max(1, Math.min(selected.length, cli.options.jobs)), weightOf: () => 1 };
  }
  const slots = Math.max(1, availableParallelism());
  const weights = new Map(selected.map((row) => [row, sizedWeight(row, slots)]));
  const [lightest = slots, next = slots] = [...weights.values()].toSorted((a, b) => a - b);
  return lightest + next > slots
    ? { slots: 1, weightOf: () => 1 }
    : { slots, weightOf: (row) => weights.get(row) ?? slots };
}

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

function colorEnvironment(cli: MonorepoCli): NodeJS.ProcessEnv {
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

function rejection(reason: unknown): Error {
  return reason instanceof Error ? reason : new Error(String(reason));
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
      throw rejection(result.reason);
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
  const semaphore = createWeightedSemaphore(capacity.slots);
  const resultsRoot = await mkdtemp(path.join(tmpdir(), 'nitpicker-projects-'));
  const broker = await startMemoryBroker(admissionMemoryMegabytes());
  const typedServer = await startTypedServer(context.cli.environment, {
    memory: broker.resident,
  });
  const runHosts = await startRunHosts(context.cli.environment);
  const pool: Pool = {
    context: withJobEnvironment(context, typedServer.environment),
    acquire: (row) => semaphore.acquire(capacity.weightOf(row)),
    ordered: inOrder(),
    resultsRoot,
    workers: startWorkerPool({
      workerScript: context.cli.projectWorker ?? WORKER_SCRIPT,
      environment: {
        ...colorEnvironment(context.cli),
        ...broker.environment,
        ...typedServer.environment,
        ...runHosts.environment,
        ...importScansEnvironment(resultsRoot),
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
