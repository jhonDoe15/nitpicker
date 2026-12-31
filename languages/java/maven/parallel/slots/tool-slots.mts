import { availableParallelism } from 'node:os';
import { machineMemory } from '../../../../../shared/processes/machine-capacity.mts';
import {
  plannedMemory,
  runMemoryShare,
} from '../../../../../shared/processes/memory/available-memory.mts';

const GIB = 1024 ** 3;
const MEMORY_PER_SLOT = 1.5 * GIB;
const TOOL_MEMORY_PERCENT = 75;
const LEAST_MUTATION_THREADS = 2;
const HEAP_GOAL = '-XX:GCTimeRatio=4';
const SHORT_RUN_COMPILER = '-XX:TieredStopAtLevel=1';
export const MINION_FLAGS = [SHORT_RUN_COMPILER, '-XX:ReservedCodeCacheSize=240m'];
const KIBI = 1024;
const HEAP_LIMIT = /^-Xmx(\d+)([kmgt]?)$/iu;

export function toolSlots(cpus = availableParallelism(), memory = plannedMemory()): number {
  const byMemory = Math.floor((memory * TOOL_MEMORY_PERCENT) / 100 / MEMORY_PER_SLOT);
  return Math.max(1, Math.min(cpus, byMemory));
}

function heapBytes(jvmArgs: readonly string[]): number | undefined {
  const sizes = jvmArgs.flatMap((flag) => {
    const [, size, unit = ''] = HEAP_LIMIT.exec(flag) ?? [];
    return size === undefined
      ? []
      : [Number(size) * KIBI ** ' kmgt'.indexOf(unit.toLowerCase() || ' ')];
  });
  return sizes.at(-1);
}

export function mutationThreads(
  slots = toolSlots(),
  jvmArgs: readonly string[] = [],
  memory = plannedMemory(),
): number {
  const heap = heapBytes(jvmArgs);
  const byHeap =
    heap === undefined ? slots : Math.floor((memory * TOOL_MEMORY_PERCENT) / 100 / heap);
  return Math.max(LEAST_MUTATION_THREADS, Math.min(slots, byHeap));
}

export function toolHeapFlags(
  slots = toolSlots(),
  share = runMemoryShare(),
  total = machineMemory(),
): string[] {
  const whole = TOOL_MEMORY_PERCENT / slots;
  const least = Math.min(whole, (MEMORY_PER_SLOT * 100) / total);
  const percentage = Math.max(whole * share, least).toFixed(1);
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

export function shortRunEnvironment(
  environment: NodeJS.ProcessEnv,
  variable: 'MAVEN_OPTS' | 'JAVA_TOOL_OPTIONS' = 'MAVEN_OPTS',
): NodeJS.ProcessEnv {
  const own = environment[variable] ?? '';
  return { ...environment, [variable]: `${SHORT_RUN_COMPILER} ${own}`.trim() };
}
