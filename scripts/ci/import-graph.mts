// A dependency-free scan of the files a module reads: the relative imports it declares and the
// path literals it passes to the file system. It runs in CI jobs that have not run `npm ci`, so it
// imports nothing but Node built-ins. The scan is a regular-expression superset of what the
// TypeScript compiler reports as imports (import-graph.test.mts checks that against every file of
// the repository): a spurious edge selects a test that did not need to run, a missing one would
// skip a test that did.
import path from 'node:path';

export const CODE_FILE = /\.(?:mts|mjs|cts|cjs|ts|js)$/u;

export const RELATIVE_IMPORT = /(?:from|import)[\s(]*['"`](\.{1,2}\/[^'"`]+)['"`]/gu;
export const RELATIVE_RE_EXPORT =
  /export\s*(?:\*|\{[^}]*\})\s*from\s*['"`](\.{1,2}\/[^'"`]+)['"`]/gu;
const REQUIRE_CALL = /\brequire\s*\(\s*['"`](\.{1,2}\/[^'"`]+)['"`]\s*\)/gu;
const STRING_LITERAL = /'([^'\\\n]*)'|"([^"\\\n]*)"|`([^`\\$\n]*)`/gu;
const ARGUMENT_GAP = /^\s*,\s*$/u;
const PLAUSIBLE_PATH = /^[\w@.\-/]+$/u;
const MAX_JOINED_PARTS = 6;
const MAX_PATH_LENGTH = 200;

export type Graph = ReadonlyMap<string, ReadonlySet<string>>;
export type Reader = (file: string) => string;

function specifiersMatching(text: string, patterns: readonly RegExp[]): string[] {
  return patterns.flatMap((pattern) =>
    [...text.matchAll(pattern)].flatMap((match) => match[1] ?? []),
  );
}

/** Relative specifiers of `from`, `import`, `import()`, `export … from` and `require()`. */
export function importSpecifiers(text: string): string[] {
  return [
    ...new Set(specifiersMatching(text, [RELATIVE_IMPORT, RELATIVE_RE_EXPORT, REQUIRE_CALL])),
  ];
}

export function reExportSpecifiers(text: string): string[] {
  return specifiersMatching(text, [RELATIVE_RE_EXPORT]);
}

function literalRuns(text: string): string[][] {
  const runs: string[][] = [];
  let previousEnd = -1;
  for (const match of text.matchAll(STRING_LITERAL)) {
    const value = match[1] ?? match[2] ?? match[3] ?? '';
    const adjacent = previousEnd >= 0 && ARGUMENT_GAP.test(text.slice(previousEnd, match.index));
    const last = runs.at(-1);
    if (adjacent && last !== undefined) {
      last.push(value);
    } else {
      runs.push([value]);
    }
    previousEnd = match.index + match[0].length;
  }
  return runs;
}

/**
 * String literals that can name a path, and the joins of adjacent literal arguments:
 * `path.join(dir, 'fixtures', 'a.json')` yields `fixtures`, `a.json` and `fixtures/a.json`.
 */
export function pathLiterals(text: string): string[] {
  const found = new Set<string>();
  for (const run of literalRuns(text)) {
    for (let start = 0; start < run.length; start += 1) {
      for (let end = start; end < Math.min(run.length, start + MAX_JOINED_PARTS); end += 1) {
        const joined = run.slice(start, end + 1).join('/');
        if (PLAUSIBLE_PATH.test(joined) && joined.length <= MAX_PATH_LENGTH) {
          found.add(joined);
        }
      }
    }
  }
  return [...found];
}

function directoriesOf(files: Iterable<string>): Set<string> {
  const directories = new Set<string>();
  for (const file of files) {
    for (let dir = path.posix.dirname(file); dir !== '.' && !directories.has(dir);) {
      directories.add(dir);
      dir = path.posix.dirname(dir);
    }
  }
  return directories;
}

function isInside(candidate: string): boolean {
  return candidate !== '' && candidate !== '.' && !candidate.startsWith('..');
}

/** The paths a literal can name for a file: next to it, or from the repository root. */
export function literalCandidates(file: string, literal: string): string[] {
  const trimmed = literal.replace(/\/+$/u, '');
  return [
    ...new Set([
      path.posix.normalize(path.posix.join(path.posix.dirname(file), trimmed)),
      path.posix.normalize(trimmed),
    ]),
  ];
}

function literalTargets(
  file: string,
  literal: string,
  { files, directories, readsDirectories }: Universe & { readonly readsDirectories: boolean },
): string[] {
  const trimmed = literal.replace(/\/+$/u, '');
  return literalCandidates(file, literal).filter((candidate) => {
    if (candidate === file || !isInside(candidate)) {
      return false;
    }
    if (files.has(candidate)) {
      return true;
    }
    if (directories.has(candidate)) {
      // A directory read as a whole counts only for tests and their support code, and only when
      // the literal names a path, not a bare word; the repository root never counts.
      return readsDirectories && trimmed.includes('/');
    }
    return false;
  });
}

type Universe = { readonly files: ReadonlySet<string>; readonly directories: ReadonlySet<string> };

/** Test code may read whole directories (fixtures); production code only names files. */
export function readsDirectories(file: string): boolean {
  return /\.test\.|(?:^|\/)test-support\//u.test(file);
}

/**
 * The edges of the `seeds` and of every code file they reach, as normalized repository paths. A
 * target that is not a tracked file or directory is kept too, so that a deleted file stays named
 * by whoever imported it.
 */
export function buildGraph(
  files: readonly string[],
  seeds: readonly string[],
  read: Reader,
): Graph {
  const universe = { files: new Set(files), directories: directoriesOf(files) };
  const graph = new Map<string, Set<string>>();
  const pending = [...seeds];
  for (let file = pending.pop(); file !== undefined; file = pending.pop()) {
    if (graph.has(file)) {
      continue;
    }
    const text = read(file);
    const dir = path.posix.dirname(file);
    const targets = new Set<string>();
    for (const specifier of importSpecifiers(text)) {
      targets.add(path.posix.normalize(path.posix.join(dir, specifier)));
    }
    for (const literal of pathLiterals(text)) {
      for (const target of literalTargets(file, literal, {
        ...universe,
        readsDirectories: readsDirectories(file),
      })) {
        targets.add(target);
      }
    }
    targets.delete(file);
    graph.set(file, targets);
    pending.push(
      ...[...targets].filter(
        (target) => universe.files.has(target) && CODE_FILE.test(target) && !graph.has(target),
      ),
    );
  }
  return graph;
}
