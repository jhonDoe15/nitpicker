import { globMatcher } from '../paths/glob.mts';
import type { Texts } from './evidence/batch-evidence.mts';
import { countedConventions, startingCounts } from './evidence/counted-conventions.mts';
import { cachedValue } from '../values/caching/cached-value.mts';
import { textsOf } from '../values/readers.mts';
import type { Convention, ConventionSource, Counts, DetectedEntry } from './convention-types.mts';

export const SAMPLE_LIMIT = 400;

type Accepts = (definition: Convention, file: string) => boolean;
type NotExcluded = (files: string[]) => string[];
type Named = (globs: readonly string[], candidates: readonly string[]) => readonly string[];

function isPinned(pinned: Readonly<Record<string, unknown>>, id: string): boolean {
  return Object.hasOwn(pinned, id) && pinned[id] !== undefined;
}

type Candidates = {
  readonly measured: readonly Convention[];
  readonly source: ConventionSource | undefined;
  readonly notExcluded: NotExcluded;
};

function withoutExcluded(exclude: readonly string[]): NotExcluded {
  const excluded = exclude.map((glob) => globMatcher(glob));
  const known = new Map<string[], string[]>();
  return (files) =>
    cachedValue(known, files, () =>
      files.filter((file) => !excluded.some((glob) => glob.test(file))),
    );
}

function namedFiles(): Named {
  const known = new Map<readonly string[], Map<string, readonly string[]>>();
  return (globs, candidates) =>
    cachedValue(
      cachedValue(known, candidates, () => new Map<string, readonly string[]>()),
      JSON.stringify(globs),
      () => {
        const matchers = globs.map((glob) => globMatcher(glob));
        return candidates.filter((file) => matchers.some((glob) => glob.test(file)));
      },
    );
}

function candidatesOf(
  { measured, source, notExcluded }: Candidates,
  options: { readonly unreadable?: true },
): string[] {
  if (measured.length === 0) {
    return [];
  }
  if (source === undefined) {
    throw new TypeError('detectConventions needs a source to measure conventions');
  }
  return notExcluded(source.paths(options));
}

export function detectConventions({
  definitions,
  source,
  pinned = {},
  exclude = [],
  accepts = () => true,
}: {
  readonly definitions: readonly Convention[];
  readonly source: ConventionSource | undefined;
  readonly pinned?: Readonly<Record<string, unknown>>;
  readonly exclude?: readonly string[];
  readonly accepts?: Accepts | undefined;
}): Record<string, DetectedEntry> {
  const measured = definitions.filter((definition) => !isPinned(pinned, definition.id));
  const pool = { measured, source, notExcluded: withoutExcluded(exclude) };
  const readable = candidatesOf(pool, {});
  const named = measured.some(({ nameOnly }) => nameOnly === true)
    ? candidatesOf(pool, { unreadable: true })
    : [];
  const filesNamed = namedFiles();
  const samples = new Map(
    measured.map((definition): [string, string[]] => [
      definition.id,
      sampleFor(
        definition,
        filesNamed(definition.files, definition.nameOnly === true ? named : readable),
        accepts,
      ),
    ]),
  );
  const texts: Texts =
    measured.length === 0 || source === undefined
      ? new Map()
      : source.readMany([
          ...new Set(measured.flatMap((definition) => filesToRead(definition, samples))),
        ]);
  const counted = countedConventions(measured, samples, texts);
  return Object.fromEntries(
    definitions.map((definition): [string, DetectedEntry] => [
      definition.id,
      isPinned(pinned, definition.id)
        ? { choice: pinned[definition.id], source: 'pinned', counts: {} }
        : detectedEntry(
            definition,
            textsOf(samples.get(definition.id)),
            counted.get(definition.id),
          ),
    ]),
  );
}

export function conventionChoices(
  detected: Readonly<Record<string, DetectedEntry>>,
  definitions: readonly { readonly id: string; readonly fallback?: unknown }[],
): Record<string, unknown> {
  return Object.fromEntries(
    definitions
      .filter(
        ({ id, fallback }) =>
          detected[id]?.followsConfig === true ||
          JSON.stringify(detected[id]?.choice) !== JSON.stringify(fallback),
      )
      .map(({ id }) => [id, detected[id]?.choice]),
  );
}

function filesToRead(definition: Convention, samples: ReadonlyMap<string, string[]>): string[] {
  const sample = textsOf(samples.get(definition.id));
  if (definition.nameOnly !== true) {
    return sample;
  }
  return definition.needsText === undefined ? [] : sample.filter(definition.needsText);
}

function sampleFor(
  definition: Convention,
  candidates: readonly string[],
  accepts: Accepts,
): string[] {
  return evenSample(
    candidates.filter((file) => accepts(definition, file)),
    definition.sampleLimit ?? SAMPLE_LIMIT,
  );
}

function detectedEntry(
  definition: Convention,
  sample: readonly string[],
  counts: Counts = startingCounts(definition),
): DetectedEntry {
  const choice = definition.kind === 'names' ? chosenNames(definition, counts) : undefined;
  const winner = definition.kind === 'names' ? undefined : winnerOf(counts, definition);
  if (choice !== undefined && choice.length > 0) {
    return { choice, source: 'majority', counts, files: sample.length };
  }
  if (winner !== undefined) {
    return { choice: winner, source: 'majority', counts, files: sample.length };
  }
  return definition.mixed !== undefined && Object.values(counts).some((count) => count > 0)
    ? { choice: definition.mixed, source: 'mixed', counts, files: sample.length }
    : { choice: definition.fallback, source: 'default', counts, files: sample.length };
}

function winnerOf(counts: Counts, definition: Convention): string | undefined {
  const followed = definition.mixed === undefined ? undefined : pluralityOf(counts, {});
  return followed !== undefined && followed === definition.mixed
    ? followed
    : pluralityOf(counts, definition);
}

function chosenNames(definition: Convention, counts: Counts): string[] {
  return (
    definition.choose?.(counts, definition) ??
    Object.entries(counts)
      .filter(([, count]) => count >= (definition.minFiles ?? Number.POSITIVE_INFINITY))
      .map(([name]) => name)
  ).toSorted();
}

type Thresholds = {
  readonly minVotes?: number;
  readonly minShare?: number;
  readonly strictMajority?: unknown;
};

function meetsThresholds(
  { top, votes }: { readonly top: number; readonly votes: number },
  { minVotes = 0, minShare, strictMajority }: Thresholds,
): boolean {
  const majority = strictMajority !== true || top * 2 > votes;
  const share = minShare === undefined || top >= minShare * votes;
  return votes >= minVotes && majority && share;
}

function pluralityOf(counts: Counts, thresholds: Thresholds): string | undefined {
  const ranked = Object.entries(counts).sort(([, left], [, right]) => right - left);
  const [first, second] = ranked;
  if (first === undefined || first[1] === 0 || second?.[1] === first[1]) {
    return undefined;
  }
  const votes = ranked.reduce((total, [, count]) => total + count, 0);
  return meetsThresholds({ top: first[1], votes }, thresholds) ? first[0] : undefined;
}

function evenSample(files: readonly string[], limit: number): string[] {
  const sorted = [...files].sort();
  if (sorted.length <= limit) {
    return sorted;
  }
  const stride = sorted.length / limit;
  return Array.from({ length: limit }, (_, index) => sorted[Math.floor(index * stride)]).filter(
    (file) => file !== undefined,
  );
}
