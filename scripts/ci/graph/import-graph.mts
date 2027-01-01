import path from 'node:path';
import { guidePagesRead, pathLiterals } from './path-literals.mts';
import { matchesPaths } from './paths.mts';

export { guidePagesRead, pathLiterals };

export const CODE_FILE = /\.(?:mts|mjs|cts|cjs|ts|js)$/u;

const RELATIVE_IMPORT = /(?:from|import)[\s(]*['"`](\.{1,2}\/[^'"`$]+)['"`]/gu;
const RELATIVE_RE_EXPORT = /export\s*(?:\*|\{[^}]*\})\s*from\s*['"`](\.{1,2}\/[^'"`$]+)['"`]/gu;
const REQUIRE_CALL = /\brequire\s*\(\s*['"`](\.{1,2}\/[^'"`$]+)['"`]\s*\)/gu;
const DYNAMIC_CALL = /(?<![\w$.])(import|require)\s*\(\s*/gu;
const IDENTIFIER_START = /[A-Za-z_$(]/u;
const ARGUMENT_END = /^\s*[,)]/u;
const RELATIVE_PREFIX = /^\.{1,2}\//u;
const MAX_CALL_LENGTH = 160;
const QUOTE_END = new Map([
  ["'", /'/u],
  ['"', /"/u],
  ['`', /`|\$\{/u],
]);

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

type ComputedImport = { readonly line: number; readonly call: string };

type Universe = { readonly files: ReadonlySet<string>; readonly directories: ReadonlySet<string> };

type Scan = {
  readonly files: readonly string[];
  readonly universe: Universe;
  readonly read: Reader;
  readonly reviews: readonly ComputedImportReview[];
};

function specifiersMatching(text: string, patterns: readonly RegExp[]): string[] {
  return patterns.flatMap((pattern) =>
    [...text.matchAll(pattern)].flatMap((match) => match.slice(1, 2)),
  );
}

/**
 * Relative specifiers of `from`, `import`, `import()`, `export … from` and `require()`. The scan
 * is a regular-expression superset of what the TypeScript compiler reports as imports
 * (import-graph.test.mts checks that against every file of the repository): a spurious edge
 * selects a test that did not need to run, a missing one would skip a test that did.
 */
export function importSpecifiers(text: string): string[] {
  return [
    ...new Set(specifiersMatching(text, [RELATIVE_IMPORT, RELATIVE_RE_EXPORT, REQUIRE_CALL])),
  ];
}

export function reExportSpecifiers(text: string): string[] {
  return specifiersMatching(text, [RELATIVE_RE_EXPORT]);
}

export type DynamicImports = {
  /** Literal prefixes of computed specifiers, such as `./rules/` in import(`./rules/${name}`). */
  readonly prefixes: readonly string[];
  /** True when a specifier has no literal prefix at all: it can name any file. */
  readonly opaque: boolean;
  /** Each call with such a specifier, by line and by its source text (whitespace collapsed). */
  readonly computed: readonly ComputedImport[];
};

function callText(text: string, start: number, argument: number): string {
  let depth = 1;
  let end = text.length;
  for (const paren of text.slice(argument).matchAll(/[()]/gu)) {
    depth += paren[0] === '(' ? 1 : -1;
    if (depth === 0) {
      end = argument + paren.index + 1;
      break;
    }
  }
  return text
    .slice(start, end)
    .replaceAll(/\s+/gu, ' ')
    .replace(/\( /u, '(')
    .slice(0, MAX_CALL_LENGTH);
}

function literalPrefix(rest: string): { prefix: string; plain: boolean } | undefined {
  const quote = rest[0] ?? '';
  const stop = QUOTE_END.get(quote);
  if (stop === undefined) {
    return undefined;
  }
  const body = rest.slice(1);
  const hit = stop.exec(body);
  if (hit === null) {
    return { prefix: body, plain: false };
  }
  const prefix = body.slice(0, hit.index);
  return { prefix, plain: hit[0] === quote && ARGUMENT_END.test(body.slice(hit.index + 1)) };
}

function computedSpecifier(rest: string): { prefix?: string; opaque: boolean } {
  const literal = literalPrefix(rest);
  if (literal === undefined) {
    return { opaque: IDENTIFIER_START.test(rest[0] ?? '') };
  }
  if (literal.plain) {
    return { opaque: false };
  }
  if (RELATIVE_PREFIX.test(literal.prefix)) {
    return { prefix: literal.prefix, opaque: false };
  }
  return { opaque: literal.prefix === '' };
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
    const found = computedSpecifier(text.slice(argument));
    if (found.prefix !== undefined) {
      prefixes.push(found.prefix);
    }
    if (found.opaque) {
      const line = text.slice(0, call.index).split('\n').length;
      computed.push({ line, call: callText(text, call.index, argument) });
    }
  }
  return { prefixes, opaque: computed.length > 0, computed };
}

function addWithAncestors(directories: Set<string>, dir: string): void {
  const segments = dir === '.' ? [] : dir.split('/');
  for (const position of segments.keys()) {
    directories.add(segments.slice(0, position + 1).join('/'));
  }
}

function directoriesOf(files: Iterable<string>): Set<string> {
  const directories = new Set<string>();
  for (const file of files) {
    addWithAncestors(directories, path.posix.dirname(file));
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

function readsDirectories(file: string): boolean {
  return /\.test\.|(?:^|\/)test-support\//u.test(file);
}

function literalTargets(file: string, literal: string, universe: Universe): string[] {
  const readsWholeDirectory = readsDirectories(file) && literal.replace(/\/+$/u, '').includes('/');
  return literalCandidates(file, literal).filter(
    (candidate) =>
      candidate !== file &&
      isInside(candidate) &&
      (universe.files.has(candidate) ||
        (readsWholeDirectory && universe.directories.has(candidate))),
  );
}

function treeOf(dir: string, prefix: string): string {
  const named = prefix.endsWith('/') ? prefix : path.posix.dirname(prefix);
  return path.posix.normalize(path.posix.join(dir, named)).replace(/\/+$/u, '');
}

function reviewTargets(file: string, call: string, scan: Scan): string[] {
  const review = scan.reviews.find((entry) => entry.file === file && entry.calls.includes(call));
  if (review === undefined || review.kind === 'unclear') {
    return [OPAQUE_IMPORT];
  }
  if (review.kind !== 'repo-files') {
    return [];
  }
  const loads = review.loads ?? [];
  return [
    `${LOADED_GLOB}${loads.join(' ')}`,
    ...scan.files.filter((candidate) => matchesPaths(candidate, loads)),
  ];
}

function computedTargets(file: string, text: string, scan: Scan): string[] {
  const dir = path.posix.dirname(file);
  const dynamic = dynamicImports(text, file);
  return [
    ...dynamic.prefixes.map((prefix) => treeOf(dir, prefix)).filter(isInside),
    ...dynamic.computed.flatMap(({ call }) => reviewTargets(file, call, scan)),
  ];
}

function fileTargets(file: string, scan: Scan): Set<string> {
  const text = scan.read(file);
  const dir = path.posix.dirname(file);
  const targets = new Set([
    ...importSpecifiers(text).map((specifier) =>
      path.posix.normalize(path.posix.join(dir, specifier)),
    ),
    ...computedTargets(file, text, scan),
    ...guidePagesRead(file, text, scan.files),
    ...pathLiterals(file, text).flatMap((literal) => literalTargets(file, literal, scan.universe)),
  ]);
  targets.delete(file);
  return targets;
}

/**
 * The edges of the `seeds` and of every code file they reach, as normalized repository paths. A
 * target that is not a tracked file or directory is kept too, so that a deleted file stays named
 * by whoever imported it. A path literal that names a directory counts only for tests and their
 * support code, and only when the literal names a path, not a bare word; the repository root never
 * counts, and production code only names files.
 */
export function buildGraph(
  files: readonly string[],
  seeds: readonly string[],
  source: { readonly read: Reader; readonly reviews?: readonly ComputedImportReview[] },
): Graph {
  const universe = { files: new Set(files), directories: directoriesOf(files) };
  const scan = { files, universe, read: source.read, reviews: source.reviews ?? [] };
  const graph = new Map<string, Set<string>>();
  const pending = [...seeds];
  for (const file of pending) {
    if (graph.has(file)) {
      continue;
    }
    const targets = fileTargets(file, scan);
    graph.set(file, targets);
    for (const target of [...targets].filter(
      (candidate) =>
        universe.files.has(candidate) && CODE_FILE.test(candidate) && !graph.has(candidate),
    )) {
      pending.push(target);
    }
  }
  return graph;
}
