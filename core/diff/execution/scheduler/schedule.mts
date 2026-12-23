import { executeAnalyzerTask } from '../process.mts';
import { localLedger, runTaskGraph } from '../graph/task-graph.mts';
import type { GraphResult, ProgressEvent } from '../graph/outcomes.mts';
import { chainedSemaphore } from '../capacity.mts';
import { MEMORY_BROKER_VARIABLE, serveLedger } from '../memory/memory-broker.mts';
import { runMemoryMegabytes } from '../../../../shared/processes/memory/available-memory.mts';
import { sharedMemoryOf } from '../../../../shared/processes/memory/memory-lease.mts';
import { resolveMaxParallel } from '../../../../shared/processes/machine-capacity.mts';
import type { AnalyzerTask } from '../tasks.mts';

export type ScheduleOptions = {
  readonly environment: NodeJS.ProcessEnv;
  readonly signal: AbortSignal;
  readonly onSettled?: ((event: ProgressEvent) => unknown) | undefined;
};

export async function scheduleTasks(
  tasks: unknown,
  { environment, signal, onSettled }: ScheduleOptions,
): Promise<GraphResult> {
  const sharedMemory = sharedMemoryOf(environment);
  const memory = localLedger(sharedMemory === undefined ? runMemoryMegabytes() : undefined);
  const leases = await serveLedger({
    semaphore: chainedSemaphore(memory.semaphore, sharedMemory),
    capacity: memory.capacity,
  });
  try {
    return await runTaskGraph(tasks, {
      maxParallel: resolveMaxParallel(environment),
      memory,
      sharedMemory,
      memoryLeases: leases.environment[MEMORY_BROKER_VARIABLE],
      execute: (task: AnalyzerTask) => executeAnalyzerTask(task, { environment, signal }),
      signal,
      onSettled,
    });
  } finally {
    await leases.close();
  }
}
