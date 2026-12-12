import { pathToFileURL } from 'node:url';
import path from 'node:path';
import { FORCE_KILL_DELAY_MS, installShutdownHandlers } from './process.mts';
import { localLedger, runTaskGraph } from './graph/task-graph.mts';
import { chainedSemaphore } from './capacity.mts';
import { MEMORY_BROKER_VARIABLE, serveLedger } from './memory/memory-broker.mts';
import { sharedMemoryOf } from '../../../shared/processes/memory/memory-lease.mts';
import { resolveMaxParallel } from '../../../shared/processes/machine-capacity.mts';
import { readStandardInput } from '../../../shared/processes/standard-input.mts';
import { fieldOf, fieldsOf } from '../../../shared/values/readers.mts';
import {
  compactJsonLines,
  writePieces,
} from '../../../shared/report-output/pieces/json-pieces.mts';
import { withInternalFrames } from '../../../shared/messages/crashes/internal-error.mts';

function applyEnvironment(settings: unknown): void {
  for (const [name, value] of Object.entries(fieldsOf(settings))) {
    if (typeof value === 'string') {
      process.env[name] = value;
    }
  }
}

/**
 * Runs the tasks and serves the scheduler's memory ledger to them, so a task that starts more
 * processes of its own takes their memory from the same budget as the other tasks.
 */
async function runWithLeases(
  tasks: unknown,
  signal: AbortSignal,
): Promise<Awaited<ReturnType<typeof runTaskGraph>>> {
  const memory = localLedger();
  const sharedMemory = sharedMemoryOf(process.env);
  const leases = await serveLedger({
    semaphore: chainedSemaphore(memory.semaphore, sharedMemory),
    capacity: memory.capacity,
  });
  try {
    return await runTaskGraph(tasks, {
      maxParallel: resolveMaxParallel(process.env),
      memory,
      sharedMemory,
      memoryLeases: leases.environment[MEMORY_BROKER_VARIABLE],
      signal,
    });
  } finally {
    await leases.close();
  }
}

export type ScheduleInput = {
  readonly read: () => Promise<Buffer>;
  readonly signal: AbortSignal;
};

export async function schedule({ read, signal }: ScheduleInput): Promise<void> {
  try {
    const input: unknown = JSON.parse((await read()).toString('utf8'));
    applyEnvironment(fieldOf(input, 'environment'));
    const result = await runWithLeases(fieldOf(input, 'tasks'), signal);
    writePieces(compactJsonLines(result), (text) => process.stdout.write(text));
    process.stdout.write('\n');
  } catch (error) {
    process.stderr.write(
      `Analyzer scheduler failed: ${withInternalFrames(error instanceof Error ? error.message : String(error), error)}\n`,
    );
    process.exitCode = 2;
  }
}

const invokedPath = process.argv[1];

if (
  invokedPath !== undefined &&
  import.meta.url === pathToFileURL(path.resolve(invokedPath)).href
) {
  const shutdownController = new AbortController();
  installShutdownHandlers(shutdownController, { forceKillDelayMs: FORCE_KILL_DELAY_MS });
  await schedule({ read: readStandardInput, signal: shutdownController.signal });
}
