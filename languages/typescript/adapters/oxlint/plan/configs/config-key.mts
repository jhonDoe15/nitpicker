import { classOf, type GlobPath, type GlobSet, globSet } from './glob-test.mts';
import {
  compiledEntry,
  defaultEntries,
  EXTERNAL,
  ignored,
  pathMatches,
  type Entry,
  type Pattern,
} from './config-match.mts';

type ConfigKey = (relativeFile: string) => string | undefined;
type EntryMatch = 'none' | 'universal' | 'specific';

const NONE: EntryMatch = 'none';
const UNIVERSAL: EntryMatch = 'universal';
const SPECIFIC: EntryMatch = 'specific';

function directoryIgnored(globalIgnores: readonly Pattern[], globs: GlobSet) {
  const cache = new Map<string, boolean>();
  return (relativeDirectory: string) => {
    if (relativeDirectory === '' || relativeDirectory === '.') {
      return false;
    }
    let checked = '';
    for (const part of relativeDirectory.split('/')) {
      checked += `${part}/`;
      const known = cache.get(checked) ?? ignored(globalIgnores, globs.path(checked), false);
      cache.set(checked, known);
      if (known) {
        return true;
      }
    }
    return false;
  };
}

function ignoresMatch({ ignores, globalIgnores }: Entry, relativeFile: GlobPath): EntryMatch {
  if (ignores === undefined) {
    return UNIVERSAL;
  }
  return globalIgnores !== undefined || ignored(ignores, relativeFile, false) ? NONE : UNIVERSAL;
}

function entryMatch(entry: Entry, relativeFile: GlobPath): EntryMatch {
  if (entry.files === undefined) {
    return ignoresMatch(entry, relativeFile);
  }
  const { specific, universal } = entry;
  if (universal.length === 0) {
    return pathMatches(entry.files, entry.ignores, relativeFile) ? SPECIFIC : NONE;
  }
  if (specific.length > 0 && pathMatches(specific, entry.ignores, relativeFile)) {
    return SPECIFIC;
  }
  return pathMatches(universal, entry.ignores, relativeFile) ? UNIVERSAL : NONE;
}

function keyOf(entries: readonly Entry[], relativeFile: GlobPath): string | undefined {
  const indices: number[] = [];
  let found = false;
  for (const [index, entry] of entries.entries()) {
    const match = entryMatch(entry, relativeFile);
    if (match !== NONE) {
      indices.push(index);
      found ||= match === SPECIFIC;
    }
  }
  return found ? indices.join(',') : undefined;
}

function fileKeyOf(entries: readonly Entry[], globalIgnores: readonly Pattern[]) {
  const known = new Map<string, { readonly key: string | undefined }>();
  return (file: GlobPath): string | undefined => {
    const pathClass = classOf(file);
    const { key } = known.get(pathClass) ?? {
      key: ignored(globalIgnores, file, false) ? undefined : keyOf(entries, file),
    };
    known.set(pathClass, { key });
    return key;
  };
}

export function configKeyOf(policyEntries: readonly unknown[]): ConfigKey | undefined {
  const globs = globSet();
  const compiled = [...defaultEntries, ...policyEntries].map((entry) =>
    compiledEntry(entry, globs),
  );
  if (!compiled.every((entry) => entry !== undefined)) {
    return undefined;
  }
  const globalIgnores = compiled.flatMap((entry) => entry.globalIgnores ?? []);
  const isDirectoryIgnored = directoryIgnored(globalIgnores, globs);
  const fileKey = fileKeyOf(compiled, globalIgnores);
  return (relativeFile) => {
    const slash = relativeFile.lastIndexOf('/');
    return EXTERNAL.test(relativeFile) ||
      isDirectoryIgnored(slash === -1 ? '' : relativeFile.slice(0, slash))
      ? undefined
      : fileKey(globs.path(relativeFile));
  };
}
