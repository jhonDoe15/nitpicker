import {
  closeSync,
  existsSync,
  lstatSync,
  openSync,
  readdirSync,
  readFileSync,
  statSync,
  writeSync,
} from 'node:fs';
import type { Dirent } from 'node:fs';
import path from 'node:path';
import { depthFirst } from './traversal.mts';

const ABSENT_CODES: ReadonlySet<unknown> = new Set(['ENOENT', 'ENOTDIR', 'ELOOP']);

export function pathInside(root: string, relative: string): string | undefined {
  const full = path.resolve(root, relative);
  const fromRoot = path.relative(path.resolve(root), full);
  if (fromRoot === '..' || fromRoot.startsWith(`..${path.sep}`) || path.isAbsolute(fromRoot)) {
    return undefined;
  }
  return full;
}

export function readOptional(
  root: string | undefined,
  relative: string | undefined,
): string | undefined {
  const file = root === undefined || relative === undefined ? undefined : path.join(root, relative);
  return file !== undefined && existsSync(file) ? readFileSync(file, 'utf8') : undefined;
}

export function readBoundedText(root: string, file: string, maxBytes: number): string | undefined {
  const full = pathInside(root, file);
  if (full === undefined) {
    return undefined;
  }
  const stats = lstatSync(full, { throwIfNoEntry: false });
  return stats?.isFile() === true && stats.size <= maxBytes
    ? readFileSync(full, 'utf8')
    : undefined;
}

export function isFile(file: string): boolean {
  return statSync(file, { throwIfNoEntry: false })?.isFile() === true;
}

export function isDirectory(directory: string): boolean {
  return statSync(directory, { throwIfNoEntry: false })?.isDirectory() === true;
}

export function isStrictlyInside(parent: string, candidate: string): boolean {
  const relative = path.relative(parent, candidate);
  const outside = relative === '..' || relative.startsWith(`..${path.sep}`);
  return relative !== '' && !outside && !path.isAbsolute(relative);
}

export function readTextIfExists(file: string): string {
  try {
    return readFileSync(file, 'utf8');
  } catch (error) {
    if (isAbsent(error)) {
      return '';
    }
    throw error;
  }
}

export function firstFileIn(root: string, names: readonly string[]): string | undefined {
  return names.map((name) => path.join(root, name)).find((file) => existsSync(file));
}

export function filesEndingWith(directories: readonly string[], extension: string): string[] {
  return directories
    .filter((directory) => existsSync(directory))
    .flatMap((directory) =>
      readdirSync(directory, { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile() && entry.name.endsWith(extension))
        .map((entry) => path.join(entry.parentPath, entry.name)),
    )
    .sort();
}

export function ancestorDirectories(directory: string): string[] {
  const found = [directory];
  for (const current of found) {
    const parent = path.dirname(current);
    if (parent !== current) {
      found.push(parent);
    }
  }
  return found;
}

export function repositoryDirectories(directory: string): string[] {
  const chain = ancestorDirectories(directory);
  const top = chain.findIndex((candidate) => existsSync(path.join(candidate, '.git')));
  return top === -1 ? [] : chain.slice(0, top + 1);
}

type Frame = { readonly absolute: string; readonly entry?: Dirent };
type FilesUnderOptions = {
  readonly skipDirectory?: (absolute: string, entry: Dirent) => boolean;
  readonly includeLinks?: true;
};

function skipNoDirectory(_absolute: string, _entry: Dirent): boolean {
  return false;
}

export function isAbsent(error: unknown): boolean {
  return error instanceof Error && 'code' in error && ABSENT_CODES.has(error.code);
}

function entriesOf(frame: Frame): Dirent[] {
  try {
    return readdirSync(frame.absolute, { withFileTypes: true });
  } catch (error) {
    if (frame.entry !== undefined && isAbsent(error)) {
      return [];
    }
    throw error;
  }
}

export function* filesUnder(
  root: string,
  { skipDirectory = skipNoDirectory, includeLinks }: FilesUnderOptions = {},
): Generator<string, void, undefined> {
  function children(frame: Frame): Frame[] {
    if (frame.entry && (!frame.entry.isDirectory() || skipDirectory(frame.absolute, frame.entry))) {
      return [];
    }
    return entriesOf(frame).map((entry) => ({
      absolute: path.join(frame.absolute, entry.name),
      entry,
    }));
  }
  for (const frame of depthFirst({ absolute: root }, children)) {
    if (frame.entry?.isFile() || (includeLinks && frame.entry?.isSymbolicLink())) {
      yield frame.absolute;
    }
  }
}

function writeAndClose<T>(
  descriptor: number,
  items: readonly T[],
  lineOf: (item: T) => string,
): void {
  try {
    for (const item of items) {
      writeSync(descriptor, `${lineOf(item)}\n`);
    }
  } finally {
    closeSync(descriptor);
  }
}

export function writeLines<T>(
  file: string,
  items: readonly T[],
  lineOf: (item: T) => string,
): void {
  writeAndClose(openSync(file, 'w'), items, lineOf);
}

export function writeNewLines<T>(
  file: string,
  items: readonly T[],
  lineOf: (item: T) => string,
): void {
  writeAndClose(openSync(file, 'wx'), items, lineOf);
}

export function readJsonFile(file: string): unknown {
  const text = readFileSync(file, 'utf8');
  try {
    const value: unknown = JSON.parse(text);
    return value;
  } catch (error) {
    throw new SyntaxError(`${file} is not valid JSON, so it cannot be read`, { cause: error });
  }
}
