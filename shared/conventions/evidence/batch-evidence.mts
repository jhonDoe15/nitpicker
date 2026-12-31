import { cachedValue } from '../../values/caching/cached-value.mts';
import { textsOf } from '../../values/readers.mts';
import type { Convention, EvidenceReader } from '../convention-types.mts';

type Evidence = NonNullable<Convention['evidence']>;
export type Texts = ReadonlyMap<string, string | undefined>;
type Samples = ReadonlyMap<string, readonly string[]>;
type Asked = { readonly text: string; readonly measures: Map<string, string> };

export type EvidenceByFile = ReadonlyMap<string, ReadonlyMap<string, readonly string[]>>;

function filesToRead(
  { mayHold }: Evidence,
  sampled: readonly string[] | undefined,
  texts: Texts,
): (readonly [file: string, text: string])[] {
  return textsOf(sampled).flatMap((file) => {
    const text = texts.get(file);
    return text === undefined || mayHold?.(text) === false ? [] : [[file, text] as const];
  });
}

function addAsked(
  files: Map<string, Asked>,
  { id, evidence }: { readonly id: string; readonly evidence: Evidence },
  toRead: readonly (readonly [file: string, text: string])[],
): void {
  for (const [file, text] of toRead) {
    const asked = cachedValue(files, file, () => ({ text, measures: new Map<string, string>() }));
    asked.measures.set(evidence.name, id);
  }
}

function askedOf(
  measured: readonly Convention[],
  samples: Samples,
  texts: Texts,
): Map<EvidenceReader, Map<string, Asked>> {
  const readers = new Map<EvidenceReader, Map<string, Asked>>();
  for (const { id, evidence } of measured) {
    if (evidence !== undefined) {
      const files = cachedValue(readers, evidence.read, () => new Map<string, Asked>());
      addAsked(files, { id, evidence }, filesToRead(evidence, samples.get(id), texts));
    }
  }
  return readers;
}

function addFound(
  found: Map<string, Map<string, readonly string[]>>,
  { file, measures }: Pick<Asked, 'measures'> & { readonly file: string },
  answer: Readonly<Record<string, readonly string[]>> | undefined,
): void {
  for (const [name, id] of measures) {
    const byFile = cachedValue(found, id, () => new Map<string, readonly string[]>());
    const evidence = answer?.[name];
    if (evidence !== undefined) {
      byFile.set(file, evidence);
    }
  }
}

/** Asks every reader for its evidence and returns the wait for the answers, so that the caller can work meanwhile. */
export function startEvidence(
  measured: readonly Convention[],
  samples: Samples,
  texts: Texts,
): () => EvidenceByFile {
  const started = [...askedOf(measured, samples, texts)].map(([read, files]) => {
    const requests = [...files].map(([file, { text, measures }]) => ({
      file,
      text,
      measures: [...measures.keys()],
    }));
    return { files: [...files], answers: read(requests) };
  });
  return () => {
    const found = new Map<string, Map<string, readonly string[]>>();
    for (const { files, answers } of started) {
      const read = answers();
      for (const [index, [file, { measures }]] of files.entries()) {
        addFound(found, { file, measures }, read[index]);
      }
    }
    return found;
  };
}
