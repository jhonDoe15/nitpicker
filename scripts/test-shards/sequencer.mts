import { readFileSync } from 'node:fs';
import path from 'node:path';

const UNMEASURED_SECONDS = 1;

export type Durations = ReadonlyMap<string, number>;

export type SequencerContext = {
  readonly config: {
    readonly root: string;
    readonly shard?: { readonly index: number; readonly count: number };
  };
};

type Specification = { readonly moduleId: string };

type Shard = { readonly load: number };

function secondsByFile(parsed: unknown, file: string): Map<string, number> {
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    throw new Error(`${file} must hold an object of seconds by test file`);
  }
  return new Map(
    Object.entries(parsed).map(([test, seconds]: [string, unknown]) => {
      if (typeof seconds !== 'number') {
        throw new Error(`${file} must hold a number of seconds for ${test}`);
      }
      return [test, seconds];
    }),
  );
}

export function readDurations(file: string): Map<string, number> {
  return secondsByFile(JSON.parse(readFileSync(file, 'utf8')), file);
}

export function weightOf(durations: Durations, file: string): number {
  return durations.get(file) ?? UNMEASURED_SECONDS;
}

export function heaviestFirst(files: readonly string[], durations: Durations): string[] {
  return files.toSorted(
    (left, right) =>
      weightOf(durations, right) - weightOf(durations, left) || left.localeCompare(right),
  );
}

function lightestShard<Item extends Shard>(shards: readonly Item[]): Item | undefined {
  return shards.reduce<Item | undefined>(
    (best, shard) => (best === undefined || shard.load < best.load ? shard : best),
    undefined,
  );
}

export function assignShards(
  files: readonly string[],
  durations: Durations,
  count: number,
): string[][] {
  const shards = Array.from({ length: count }, () => ({ load: 0, files: new Array<string>() }));
  for (const file of heaviestFirst([...new Set(files)], durations)) {
    const target = lightestShard(shards);
    if (target !== undefined) {
      target.files.push(file);
      target.load += weightOf(durations, file);
    }
  }
  return shards.map((shard) => shard.files);
}

export type DurationSequencer = {
  readonly shard: <Item extends Specification>(specifications: readonly Item[]) => Item[];
  readonly sort: <Item extends Specification>(specifications: readonly Item[]) => Item[];
};

export function createDurationSequencer(
  context: SequencerContext,
  durations: Durations,
): DurationSequencer {
  function fileOf(specification: Specification): string {
    return path.relative(context.config.root, specification.moduleId).split(path.sep).join('/');
  }
  function inFileOrder<Item extends Specification>(
    specifications: readonly Item[],
    files: readonly string[],
  ): Item[] {
    return files.flatMap((file) =>
      specifications.filter((specification) => fileOf(specification) === file),
    );
  }
  function filesOf(specifications: readonly Specification[]): string[] {
    return specifications.map(fileOf);
  }
  return {
    shard: (specifications) => {
      const { shard } = context.config;
      const files =
        shard === undefined
          ? undefined
          : assignShards(filesOf(specifications), durations, shard.count)[shard.index - 1];
      if (files === undefined) {
        throw new Error('The duration sequencer shards only a run started with a valid --shard');
      }
      return inFileOrder(specifications, files);
    },
    sort: (specifications) =>
      inFileOrder(specifications, heaviestFirst([...new Set(filesOf(specifications))], durations)),
  };
}
