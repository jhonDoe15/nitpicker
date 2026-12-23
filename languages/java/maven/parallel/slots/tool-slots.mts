import { availableParallelism } from 'node:os';
import {
  plannedMemory,
  runMemoryShare,
} from '../../../../../shared/processes/memory/available-memory.mts';

const GIB = 1024 ** 3;
const MEMORY_PER_SLOT = 1.5 * GIB;
const TOOL_MEMORY_PERCENT = 75;
const HEAP_GOAL = '-XX:GCTimeRatio=4';

export function toolSlots(cpus = availableParallelism(), memory = plannedMemory()): number {
  const byMemory = Math.floor((memory * TOOL_MEMORY_PERCENT) / 100 / MEMORY_PER_SLOT);
  return Math.max(1, Math.min(cpus, byMemory));
}

export function toolHeapFlags(slots = toolSlots(), share = runMemoryShare()): string[] {
  const percentage = ((TOOL_MEMORY_PERCENT * share) / slots).toFixed(1);
  return [`-XX:MaxRAMPercentage=${percentage}`, HEAP_GOAL];
}

export function withToolHeap(jvmArgs: readonly string[], slots = toolSlots()): string[] {
  const sized = jvmArgs.some((flag) => /^-Xmx|^-XX:(?:Max|Initial|Min)RAMPercentage=/u.test(flag));
  return sized ? [...jvmArgs] : [...toolHeapFlags(slots), ...jvmArgs];
}

export function javaOptions(slots: number, environment: NodeJS.ProcessEnv): string {
  const own = (environment['JDK_JAVA_OPTIONS'] ?? '').split(/\s+/u).filter((flag) => flag !== '');
  return withToolHeap(own, slots).join(' ');
}
