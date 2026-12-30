import { ESLint } from 'eslint';
import { fieldOf, listOf } from '../../../../../../shared/values/readers.mts';
import type { GlobPath, GlobSet, GlobTest } from './glob-test.mts';

type Pattern = { readonly hit: GlobTest; readonly flipped: GlobTest; readonly negated: boolean };
type FilesElement = { readonly hit: GlobTest; readonly universal: boolean };
type Entry = {
  readonly files: readonly FilesElement[] | undefined;
  readonly specific: readonly FilesElement[];
  readonly universal: readonly FilesElement[];
  readonly ignores: readonly Pattern[] | undefined;
  readonly globalIgnores: readonly Pattern[] | undefined;
};
type Compiled<Value> = { readonly value: Value | undefined };

const META_FIELDS = new Set(['name', 'basePath']);
const UNIVERSAL = /^\*$|^!|\/\*{1,2}$/u;
const CURRENT_DIRECTORY = './';
const NEGATED_CURRENT_DIRECTORY = '!./';
const EXTERNAL = /^\.\.(?:\/|$)/u;

const defaultEntries: readonly unknown[] = listOf(ESLint.defaultConfig);

function normalizedPattern(pattern: string) {
  if (pattern.startsWith(CURRENT_DIRECTORY)) {
    return pattern.slice(CURRENT_DIRECTORY.length);
  }
  return pattern.startsWith(NEGATED_CURRENT_DIRECTORY)
    ? `!${pattern.slice(NEGATED_CURRENT_DIRECTORY.length)}`
    : pattern;
}

function compiledPattern(pattern: unknown, globs: GlobSet): Pattern | undefined {
  if (typeof pattern !== 'string') {
    return undefined;
  }
  const normalized = normalizedPattern(pattern);
  return { negated: normalized.startsWith('!'), ...globs.tests(normalized) };
}

function allCompiled<Compiled>(
  sources: readonly unknown[],
  compile: (source: unknown) => Compiled | undefined,
): Compiled[] | undefined {
  const compiled = sources.map(compile);
  return compiled.every((item) => item !== undefined) ? compiled : undefined;
}

function compiledPatterns(patterns: readonly unknown[], globs: GlobSet) {
  return allCompiled(patterns, (pattern) => compiledPattern(pattern, globs));
}

function filesElement(element: unknown, globs: GlobSet): FilesElement | undefined {
  const sources = Array.isArray(element) ? listOf(element) : [element];
  const patterns = compiledPatterns(sources, globs);
  if (patterns === undefined) {
    return undefined;
  }
  return {
    hit: (relativePath: GlobPath) => patterns.every((pattern) => pattern.hit(relativePath)),
    universal: sources.every((source) => UNIVERSAL.test(normalizedPattern(String(source)))),
  };
}

function compiledFiles(files: unknown, globs: GlobSet) {
  return allCompiled(listOf(files), (element) => filesElement(element, globs));
}

function isPlainEntry(entry: unknown): entry is object {
  return (
    typeof entry === 'object' &&
    entry !== null &&
    !Array.isArray(entry) &&
    fieldOf(entry, 'basePath') === undefined
  );
}

function compiledField<Value>(
  value: unknown,
  compile: (value: unknown) => Value | undefined,
): Compiled<Value> | undefined {
  if (value === undefined) {
    return { value: undefined };
  }
  const compiled = compile(value);
  return compiled === undefined ? undefined : { value: compiled };
}

function hasOneField(entry: object): boolean {
  return Object.keys(entry).filter((key) => !META_FIELDS.has(key)).length === 1;
}

function compiledEntry(entry: unknown, globs: GlobSet): Entry | undefined {
  if (!isPlainEntry(entry)) {
    return undefined;
  }
  const files = compiledField(fieldOf(entry, 'files'), (value) => compiledFiles(value, globs));
  const ignores = compiledField(fieldOf(entry, 'ignores'), (value) =>
    compiledPatterns(listOf(value), globs),
  );
  if (files === undefined || ignores === undefined) {
    return undefined;
  }
  const elements = files.value ?? [];
  return {
    files: files.value,
    specific: elements.filter((element) => !element.universal),
    universal: elements.filter((element) => element.universal),
    ignores: ignores.value,
    globalIgnores: hasOneField(entry) ? ignores.value : undefined,
  };
}

function ignored(ignores: readonly Pattern[], relativePath: GlobPath, start: boolean): boolean {
  return ignores.reduce((isIgnored, pattern) => {
    if (!isIgnored) {
      return !pattern.negated && pattern.hit(relativePath);
    }
    return pattern.negated ? !pattern.flipped(relativePath) : isIgnored;
  }, start);
}

function pathMatches(
  files: readonly FilesElement[],
  ignores: Entry['ignores'],
  relativePath: GlobPath,
): boolean {
  return (
    files.some((element) => element.hit(relativePath)) &&
    !ignored(ignores ?? [], relativePath, false)
  );
}

export { compiledEntry, defaultEntries, EXTERNAL, ignored, pathMatches };
export type { Entry, Pattern };
