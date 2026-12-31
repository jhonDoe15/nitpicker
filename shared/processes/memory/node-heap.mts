import { getHeapStatistics } from 'node:v8';
import { machineMemory, resolveMaxParallel } from '../machine-capacity.mts';

export type HeapBudget = {
  readonly memory: number;
  readonly parallel: number;
  readonly defaultLimit: number;
};

type Environment = Readonly<Record<string, string | undefined>>;
type RuntimeVersions = Readonly<Record<string, string | undefined>>;

const MIB = 1024 ** 2;
const TOOL_MEMORY_PERCENT = 75;
const ADMISSION_MEMORY_PERCENT = 90;
const SHARED_COMPILER_SHARE = 6;
const SHARED_COMPILER_FLOOR = 2048 * MIB;
const OTHER_ANALYZER_RESERVE = 1536 * MIB;
const DEFAULT_HEAP_SHARERS = 4;
const HEAP_FLAG = /--max[-_]old[-_]space[-_]size[=\s](?<megabytes>\d+)/u;
const SEMI_SPACE_FLAG = /--max[-_]semi[-_]space[-_]size\b/u;
const SEMI_SPACE_MEGABYTES = 64;
const OUT_OF_MEMORY = /JavaScript heap out of memory|Reached heap limit/u;

export function usableMemoryMegabytes(memory: number = machineMemory()): number {
  return Math.floor((memory * TOOL_MEMORY_PERCENT) / 100 / MIB);
}

export function admissionMemoryMegabytes(memory: number = machineMemory()): number {
  return Math.floor((memory * ADMISSION_MEMORY_PERCENT) / 100 / MIB);
}

export function nodeHeapMegabytes({ memory, parallel, defaultLimit }: HeapBudget): number {
  const budget = (memory * TOOL_MEMORY_PERCENT) / 100 - (parallel - 1) * OTHER_ANALYZER_RESERVE;
  return Math.floor(Math.max(defaultLimit, budget) / MIB);
}

export function heapMegabytesOf(nodeOptions: string | undefined): number | undefined {
  const megabytes = HEAP_FLAG.exec(nodeOptions ?? '')?.groups?.['megabytes'];
  return megabytes === undefined ? undefined : Number(megabytes);
}

export function admittedHeapMegabytes(budget: HeapBudget, admittedMegabytes: number): number {
  return Math.max(
    nodeHeapMegabytes(budget),
    Math.min(admittedMegabytes, usableMemoryMegabytes(budget.memory)),
  );
}

function withSemiSpace(
  nodeOptions: string,
  versions: RuntimeVersions,
  megabytes = SEMI_SPACE_MEGABYTES,
): string {
  const onNode = versions['deno'] === undefined && versions['bun'] === undefined;
  return !onNode || SEMI_SPACE_FLAG.test(nodeOptions)
    ? nodeOptions
    : `${nodeOptions} --max-semi-space-size=${String(megabytes)}`.trim();
}

function heapSharers(environment: Environment): number {
  const parallel = resolveMaxParallel(environment);
  return environment['NITPICKER_MAX_PARALLEL'] === undefined
    ? Math.min(DEFAULT_HEAP_SHARERS, parallel)
    : parallel;
}

type NodeHeapOptions = {
  readonly budget?: Omit<HeapBudget, 'parallel'>;
  readonly admittedMegabytes?: number;
  readonly versions?: RuntimeVersions;
  readonly semiSpaceMegabytes?: number | undefined;
};

export function withNodeHeap(
  environment: Environment,
  {
    budget = { memory: machineMemory(), defaultLimit: getHeapStatistics().heap_size_limit },
    admittedMegabytes = 0,
    versions = process.versions,
    semiSpaceMegabytes,
  }: NodeHeapOptions = {},
): Environment {
  const nodeOptions = environment['NODE_OPTIONS'] ?? '';
  if (heapMegabytesOf(nodeOptions) !== undefined) {
    return {
      ...environment,
      NODE_OPTIONS: withSemiSpace(nodeOptions, versions, semiSpaceMegabytes),
    };
  }
  const megabytes = admittedHeapMegabytes(
    { ...budget, parallel: heapSharers(environment) },
    admittedMegabytes,
  );
  return {
    ...environment,
    NODE_OPTIONS: withSemiSpace(
      `${nodeOptions} --max-old-space-size=${String(megabytes)}`.trim(),
      versions,
      semiSpaceMegabytes,
    ),
  };
}

export function isOutOfMemory(stderr: string): boolean {
  return OUT_OF_MEMORY.test(stderr);
}

export function heapDescription(nodeOptions: string | undefined): string {
  const megabytes = heapMegabytesOf(nodeOptions);
  return megabytes === undefined ? "Node's default heap" : `${String(megabytes)} MB heap`;
}

export const MEMORY_ADVICE =
  'Lower NITPICKER_MAX_PARALLEL so it gets a larger share of the machine, or give it more heap ' +
  'with NODE_OPTIONS=--max-old-space-size=<MB>, and rerun.';

/** The soft heap limit of a compiler that stays up for a whole run: a sixth of the machine's memory, 2 GiB at least. */
export function sharedCompilerLimitMegabytes(memory: number = machineMemory()): number {
  return Math.floor(Math.max(SHARED_COMPILER_FLOOR, memory / SHARED_COMPILER_SHARE) / MIB);
}
