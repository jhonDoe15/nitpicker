import { projectRelative } from '../execution/project-paths.mts';
import { fieldOf, listOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';

export type Region = {
  readonly line: number;
  readonly column: number;
  readonly endLine: number;
  readonly endColumn: number;
  readonly count: number;
};

export type BranchRegion = Omit<Region, 'count'> & {
  readonly trueCount: number;
  readonly falseCount: number;
};

/** A function of the project's own code, with the closures and blocks it holds folded in. */
export type CoveredFunction = {
  readonly file: string;
  readonly name: string;
  readonly start: number;
  readonly end: number;
  readonly count: number;
  readonly regions: readonly Region[];
  readonly branches: readonly BranchRegion[];
};

type Record = Omit<CoveredFunction, 'name'>;

const CODE_REGION = 0;
const OWN_FILE = 0;
const KIND_AT = 7;
const FILE_AT = 5;
const BRANCH_FILE_AT = 6;
const FUNCTION_NAME = /\bfn\s+(?<name>\w+)/u;

function numbersOf(value: unknown): number[] {
  return listOf(value).map((entry) => (typeof entry === 'number' ? entry : Number.NaN));
}

function regionOf([line = 0, column = 0, endLine = 0, endColumn = 0, count = 0]: number[]): Region {
  return { line, column, endLine, endColumn, count };
}

function branchOf([
  line = 0,
  column = 0,
  endLine = 0,
  endColumn = 0,
  trueCount = 0,
  falseCount = 0,
]: number[]): BranchRegion {
  return { line, column, endLine, endColumn, trueCount, falseCount };
}

function recordOf(projectRoot: string, entry: unknown): Record | undefined {
  const [filename = ''] = textsOf(fieldOf(entry, 'filenames'));
  const file = projectRelative(projectRoot, filename);
  const regions = listOf(fieldOf(entry, 'regions'))
    .map(numbersOf)
    .filter((region) => region[KIND_AT] === CODE_REGION && region[FILE_AT] === OWN_FILE)
    .map(regionOf);
  if (file === undefined || regions.length === 0) {
    return undefined;
  }
  const branches = listOf(fieldOf(entry, 'branches'))
    .map(numbersOf)
    .filter((branch) => branch[BRANCH_FILE_AT] === OWN_FILE)
    .map(branchOf);
  const count = fieldOf(entry, 'count');
  return {
    file,
    start: regions.reduce((least, { line }) => Math.min(least, line), Infinity),
    end: regions.reduce((most, { endLine }) => Math.max(most, endLine), -Infinity),
    count: typeof count === 'number' ? count : 0,
    regions,
    branches,
  };
}

function positionKey({ line, column, endLine, endColumn }: Omit<Region, 'count'>): string {
  return [line, column, endLine, endColumn].join(':');
}

function summed<Entry extends Omit<Region, 'count'>>(
  entries: readonly Entry[],
  add: (left: Entry, right: Entry) => Entry,
): Entry[] {
  const merged = new Map<string, Entry>();
  for (const entry of entries) {
    const key = positionKey(entry);
    const known = merged.get(key);
    merged.set(key, known === undefined ? entry : add(known, entry));
  }
  return [...merged.values()];
}

function mergedRecords(records: readonly Record[]): Record[] {
  const groups = Map.groupBy(
    records,
    ({ file, start, end }) => `${file}:${String(start)}:${String(end)}`,
  );
  return [...groups.values()].flatMap((group) => {
    const [first] = group;
    if (first === undefined) {
      return [];
    }
    return {
      ...first,
      count: group.reduce((sum, { count }) => sum + count, 0),
      regions: summed(
        group.flatMap(({ regions }) => regions),
        (left, right) => ({ ...left, count: left.count + right.count }),
      ),
      branches: summed(
        group.flatMap(({ branches }) => branches),
        (left, right) => ({
          ...left,
          trueCount: left.trueCount + right.trueCount,
          falseCount: left.falseCount + right.falseCount,
        }),
      ),
    };
  });
}

function contains(outer: Record, inner: Record): boolean {
  return (
    outer !== inner &&
    outer.file === inner.file &&
    outer.start <= inner.start &&
    inner.end <= outer.end
  );
}

function holderOf(named: readonly Record[], record: Record): Record | undefined {
  return named.reduce<Record | undefined>(
    (innermost, fn) =>
      contains(fn, record) && (innermost === undefined || fn.start >= innermost.start)
        ? fn
        : innermost,
    undefined,
  );
}

/**
 * The project's functions in a `cargo llvm-cov report --json` report. Generic functions measured
 * once per type they were built for are merged into one; closures and async blocks, which the
 * report lists as functions of their own, are folded into the named function that holds them.
 */
export function coveredFunctions(
  text: string,
  { projectRoot, lineOf }: { projectRoot: string; lineOf: (file: string, line: number) => string },
): CoveredFunction[] {
  const [data] = listOf(fieldOf(parseJson(text), 'data'));
  const records = mergedRecords(
    listOf(fieldOf(data, 'functions'))
      .map((entry) => recordOf(projectRoot, entry))
      .filter((record) => record !== undefined),
  );
  const names = new Map(
    records.map((record) => [
      record,
      FUNCTION_NAME.exec(lineOf(record.file, record.start))?.groups?.['name'],
    ]),
  );
  const named = records.filter((record) => names.get(record) !== undefined);
  const folded = records.filter((record) => names.get(record) === undefined);
  return named.map((fn) => {
    const inner = folded.filter((record) => holderOf(named, record) === fn);
    return {
      ...fn,
      name: names.get(fn) ?? '',
      regions: [...fn.regions, ...inner.flatMap(({ regions }) => regions)],
      branches: [...fn.branches, ...inner.flatMap(({ branches }) => branches)],
    };
  });
}
