import { byText } from '../../text-order/by-text.mts';
import { occurrenceCounts } from '../../values/counting/occurrence-counts.mts';
import { textsOf } from '../../values/readers.mts';
import type { Convention, Counts } from '../convention-types.mts';
import { type EvidenceByFile, startEvidence, type Texts } from './batch-evidence.mts';

type Tally = {
  readonly definition: Convention;
  readonly occurrences: ReadonlyMap<string, number>;
  readonly counts: Counts;
};

export function startingCounts(definition: Convention): Counts {
  return definition.kind === 'names'
    ? {}
    : Object.fromEntries((definition.options ?? []).map((option): [string, number] => [option, 0]));
}

type Counted = {
  readonly file: string;
  readonly text: string | undefined;
  readonly times: number;
  readonly evidence: readonly string[] | undefined;
};

function countOption(
  { definition, counts }: Tally,
  { file, text, times, evidence }: Counted,
): void {
  const option =
    text === undefined && definition.nameOnly !== true
      ? undefined
      : definition.measure?.(text, file, evidence);
  if (typeof option === 'string' && option in counts) {
    addTimes(counts, option, times);
  }
}

function addTimes(counts: Counts, name: string, times: number): void {
  counts[name] = (counts[name] ?? 0) + times;
}

function countNames({ definition, counts }: Tally, { file, text, times, evidence }: Counted): void {
  const names = text === undefined ? [] : textsOf(definition.measure?.(text, file, evidence));
  for (const name of new Set(names)) {
    addTimes(counts, name, times);
  }
}

type Read = { readonly texts: Texts; readonly evidence: EvidenceByFile };

function countFile(tally: Tally, file: string, { texts, evidence }: Read): void {
  const times = tally.occurrences.get(file) ?? 0;
  if (times === 0) {
    return;
  }
  const counted = {
    file,
    text: texts.get(file),
    times,
    evidence: evidence.get(tally.definition.id)?.get(file),
  };
  if (tally.definition.kind === 'names') {
    countNames(tally, counted);
  } else {
    countOption(tally, counted);
  }
}

function asksEvidence({ definition }: Tally): boolean {
  return definition.evidence !== undefined;
}

function countFiles(tallies: readonly Tally[], read: Read): void {
  const files = [
    ...new Set(tallies.flatMap(({ occurrences }) => [...occurrences.keys()])),
  ].toSorted(byText);
  for (const file of files) {
    for (const tally of tallies) {
      countFile(tally, file, read);
    }
  }
}

export function countedConventions(
  measured: readonly Convention[],
  samples: ReadonlyMap<string, readonly string[]>,
  texts: Texts,
): Map<string, Counts> {
  const tallies = measured.map((definition): Tally => ({
    definition,
    occurrences: occurrenceCounts(textsOf(samples.get(definition.id))),
    counts: startingCounts(definition),
  }));
  const evidence = startEvidence(measured, samples, texts);
  const withoutEvidence = tallies.filter((tally) => !asksEvidence(tally));
  countFiles(withoutEvidence, { texts, evidence: new Map() });
  countFiles(tallies.filter(asksEvidence), { texts, evidence: evidence() });
  return new Map(tallies.map(({ definition, counts }) => [definition.id, counts]));
}
