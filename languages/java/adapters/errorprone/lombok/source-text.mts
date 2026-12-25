import { existsSync, readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { WHOLE_SOURCE } from '../../../builds/errorprone/skip/source-set-plan.mts';

const ALIASES: readonly (readonly [RegExp, string])[] = [
  [/^cp(\d+)$/iu, 'windows-$1'],
  [/^iso8859_(\d+)$/iu, 'iso-8859-$1'],
  [/^utf8$/iu, 'utf-8'],
];

function decoderFor(encoding: string): { decoder: TextDecoder; unsupported?: string } {
  const label = ALIASES.reduce((name, [pattern, alias]) => name.replace(pattern, alias), encoding);
  try {
    return { decoder: new TextDecoder(label, { ignoreBOM: true }) };
  } catch {
    return { decoder: new TextDecoder('utf-8', { ignoreBOM: true }), unsupported: label };
  }
}

type Encodings = ReadonlyMap<string, string>;
export type SourceLists = Map<string, Encodings>;

function sourceEncodings(reportRoot: string): Encodings {
  const work = path.join(reportRoot, 'errorprone');
  const argumentFiles = existsSync(work)
    ? readdirSync(work).filter((name) => name.endsWith('.args'))
    : [];
  return new Map(
    argumentFiles.flatMap((name) => {
      const lines = readFileSync(path.join(work, name), 'utf8').split(/\r?\n/u);
      const separator = lines.indexOf('--sources');
      const head = lines.slice(0, separator);
      const flag = head.indexOf('-encoding');
      const encoding = flag === -1 ? 'utf-8' : (head[flag + 1] ?? 'utf-8');
      const whole = head.filter((line) => line.startsWith(WHOLE_SOURCE));
      const sources =
        whole.length === 0
          ? lines.slice(separator + 1)
          : whole.map((line) => line.slice(WHOLE_SOURCE.length));
      return sources
        .filter((line) => line !== '')
        .map((source): [string, string] => [source, encoding]);
    }),
  );
}

export function compiledSources(reportRoot: string): string[] {
  return [...sourceEncodings(reportRoot).keys()];
}

function readerOf(encodings: Encodings): (file: unknown) => string {
  const decoders = new Map<string, TextDecoder>();
  return (file: unknown) => {
    if (typeof file !== 'string' || !existsSync(file)) {
      return '';
    }
    const encoding = encodings.get(file) ?? 'utf-8';
    const decoder = decoders.get(encoding) ?? decoderFor(encoding).decoder;
    decoders.set(encoding, decoder);
    return decoder.decode(readFileSync(file));
  };
}

export function sourceReader(reportRoot: string): (file: unknown) => string {
  return readerOf(sourceEncodings(reportRoot));
}

function listedIn(lists: SourceLists, reportRoot: string): Encodings {
  const listed = lists.get(reportRoot) ?? sourceEncodings(reportRoot);
  lists.set(reportRoot, listed);
  return listed;
}

export function projectSources(
  reportRoots: readonly string[],
  lists: SourceLists = new Map(),
): {
  readonly sources: string[];
  readonly readSource: (file: string) => string;
  readonly keyOf: (file: string) => string;
} {
  const encodings = new Map(reportRoots.toReversed().flatMap((root) => [...listedIn(lists, root)]));
  return {
    sources: [...encodings.keys()],
    readSource: readerOf(encodings),
    keyOf: (file) => `${encodings.get(file) ?? ''}\0${file}`,
  };
}
