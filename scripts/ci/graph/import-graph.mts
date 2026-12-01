// A dependency-free scan of the files a module reads: the relative imports it declares and the
// path literals it passes to the file system. It runs in CI jobs that have not run `npm ci`, so it
// imports nothing but Node built-ins. The scan is a regular-expression superset of what the
// TypeScript compiler reports as imports (import-graph.test.mts checks that against every file of
// the repository): a spurious edge selects a test that did not need to run, a missing one would
// skip a test that did.
import path from 'node:path';
import { matchesPaths } from './paths.mts';

export const CODE_FILE = /\.(?:mts|mjs|cts|cjs|ts|js)$/u;

export const RELATIVE_IMPORT = /(?:from|import)[\s(]*['"`](\.{1,2}\/[^'"`$]+)['"`]/gu;
export const RELATIVE_RE_EXPORT =
  /export\s*(?:\*|\{[^}]*\})\s*from\s*['"`](\.{1,2}\/[^'"`$]+)['"`]/gu;
const REQUIRE_CALL = /\brequire\s*\(\s*['"`](\.{1,2}\/[^'"`$]+)['"`]\s*\)/gu;
const STRING_LITERAL = /'([^'\\\n]*)'|"([^"\\\n]*)"|`([^`\\$\n]*)`/gu;
const ARGUMENT_GAP = /^\s*,\s*$/u;
const PLAUSIBLE_PATH = /^[\w@.\-/]+$/u;
const MAX_JOINED_PARTS = 6;
const MAX_PATH_LENGTH = 200;

/** The node of a file that imports a module by an expression with no literal prefix. */
export const OPAQUE_IMPORT = '*dynamic-import*';

/**
 * Prefix of the node that stands for the space-separated globs a reviewed loader can load, so that
 * a deleted file they match still selects the loader's tests.
 */
export const LOADED_GLOB = 'loads:';

/**
 * A reviewed computed import: `calls` are the call texts of `dynamicImports` in `file`. Only
 * `repo-files` adds edges (to `loads`); `unclear`, like a call that is not listed, makes the file
 * opaque; the other kinds load nothing of this repository.
 */
export type ComputedImportReview = {
  readonly file: string;
  readonly kind: 'project-files' | 'package' | 'not-a-call' | 'repo-files' | 'unclear';
  readonly calls: readonly string[];
  readonly loads?: readonly string[];
  readonly reason: string;
};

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

const DYNAMIC_CALL = /(?<![\w$.])(import|require)\s*\(\s*/gu;
const IDENTIFIER_START = /[A-Za-z_$(]/u;

export type DynamicImports = {
  /** Literal prefixes of computed specifiers, such as `./rules/` in import(`./rules/${name}`). */
  readonly prefixes: readonly string[];
  /** True when a specifier has no literal prefix at all: it can name any file. */
  readonly opaque: boolean;
  /** Each call with such a specifier, by line and by its source text (whitespace collapsed). */
  readonly computed: readonly ComputedImport[];
};

export type ComputedImport = { readonly line: number; readonly call: string };

const MAX_CALL_LENGTH = 160;

/** The source text of a call from `import(` or `require(` to its closing parenthesis. */
function callText(text: string, start: number, argument: number): string {
  let depth = 1;
  let at = argument;
  for (; at < text.length && depth > 0; at += 1) {
    if (text[at] === '(') {
      depth += 1;
    } else if (text[at] === ')') {
      depth -= 1;
    }
  }
  return text
    .slice(start, at)
    .replaceAll(/\s+/gu, ' ')
    .replace(/\( /u, '(')
    .slice(0, MAX_CALL_LENGTH);
}

function literalPrefix(rest: string): { prefix: string; plain: boolean } | undefined {
  const quote = rest[0];
  if (quote !== "'" && quote !== '"' && quote !== '`') {
    return undefined;
  }
  let prefix = '';
  for (let at = 1; at < rest.length; at += 1) {
    const char = rest[at];
    if (char === quote) {
      return { prefix, plain: /^\s*[,)]/u.test(rest.slice(at + 1)) };
    }
    if (quote === '`' && char === '$' && rest[at + 1] === '{') {
      return { prefix, plain: false };
    }
    prefix += char ?? '';
  }
  return { prefix, plain: false };
}

/**
 * Dynamic `import()` and `require()` whose specifier is computed. Conservative on purpose: a
 * computed specifier makes the file depend on the whole tree its literal prefix names, or on any
 * file when there is no prefix. `require` counts only in files that can call it, because the word
 * also fills Kotlin and Java sources held in string literals.
 */
export function dynamicImports(text: string, file: string): DynamicImports {
  const requires = !/\.m[jt]s$/u.test(file) || text.includes('createRequire');
  const prefixes: string[] = [];
  const computed: ComputedImport[] = [];
  for (const call of text.matchAll(DYNAMIC_CALL)) {
    if (call[1] === 'require' && !requires) {
      continue;
    }
    const argument = call.index + call[0].length;
    const rest = text.slice(argument);
    const literal = literalPrefix(rest);
    let opaque = false;
    if (literal === undefined) {
      opaque = IDENTIFIER_START.test(rest[0] ?? '');
    } else if (!literal.plain) {
      if (/^\.{1,2}\//u.test(literal.prefix)) {
        prefixes.push(literal.prefix);
      } else {
        opaque = literal.prefix === '';
      }
    }
    if (opaque) {
      computed.push({
        line: text.slice(0, call.index).split('\n').length,
        call: callText(text, call.index, argument),
      });
    }
  }
  return { prefixes, opaque: computed.length > 0, computed };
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
  reviews: readonly ComputedImportReview[] = [],
): Graph {
  const universe = { files: new Set(files), directories: directoriesOf(files) };
  const reviewOf = (file: string, call: string): ComputedImportReview | undefined =>
    reviews.find((review) => review.file === file && review.calls.includes(call));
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
    const dynamic = dynamicImports(text, file);
    for (const prefix of dynamic.prefixes) {
      const named = prefix.endsWith('/') ? prefix : path.posix.dirname(prefix);
      const tree = path.posix.normalize(path.posix.join(dir, named)).replace(/\/+$/u, '');
      if (isInside(tree)) {
        targets.add(tree);
      }
    }
    for (const { call } of dynamic.computed) {
      const review = reviewOf(file, call);
      if (review === undefined || review.kind === 'unclear') {
        targets.add(OPAQUE_IMPORT);
      } else if (review.kind === 'repo-files') {
        const loads = review.loads ?? [];
        targets.add(`${LOADED_GLOB}${loads.join(' ')}`);
        for (const target of files.filter((candidate) => matchesPaths(candidate, loads))) {
          targets.add(target);
        }
      }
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
