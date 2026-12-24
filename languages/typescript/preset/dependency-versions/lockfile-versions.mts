import { existsSync } from 'node:fs';
import path from 'node:path';
import {
  ancestorDirectories,
  firstFileIn,
  readTextIfExists as untypedReadTextIfExists,
} from '../../../../shared/filesystem.mts';
import { leadingSpaces } from '../../../../shared/conventions/lines.mts';
import { fieldOf, fieldsOf, textOf } from '../../../../shared/values/readers.mts';

const readTextIfExists: (file: string) => string = untypedReadTextIfExists;

type LockedVersion = { readonly version: string; readonly lockfile: string };

type Request = {
  readonly lockRoot: string;
  readonly projectRoot: string;
  readonly name: string;
  readonly declared: string | undefined;
};

type Reader = { readonly file: string; readonly read: (text: string, request: Request) => unknown };

const VERSION = /^\d+\.\d+\.\d\S*$/u;
const PEER_SUFFIX = /[(_].*$/u;
const QUOTES = /^["']|["']$/gu;

function importerKey({ lockRoot, projectRoot }: Request): string {
  return path.relative(lockRoot, projectRoot).split(path.sep).join('/');
}

function packageLockVersion(text: string, request: Request): unknown {
  const lock: unknown = JSON.parse(text);
  const packages = fieldsOf(fieldOf(lock, 'packages'));
  const key = importerKey(request);
  const nested = key === '' ? undefined : packages[`${key}/node_modules/${request.name}`];
  const hoisted = packages[`node_modules/${request.name}`];
  const legacy = fieldOf(fieldOf(lock, 'dependencies'), request.name);
  return fieldOf(nested ?? hoisted ?? legacy, 'version');
}

function isContent(line: string): boolean {
  const trimmed = line.trim();
  return trimmed !== '' && !trimmed.startsWith('#');
}

type Block = { readonly start: number; readonly end: number; readonly indent: number };

function keyedValue(line: string, key: string): string | undefined {
  const trimmed = line.trim();
  const quoted = [key, `'${key}'`, `"${key}"`].find((form) => trimmed.startsWith(`${form}:`));
  return quoted === undefined ? undefined : trimmed.slice(quoted.length + 1).trim();
}

function blockEnd(lines: readonly string[], { start, end, indent }: Block): number {
  const next = lines.findIndex(
    (line, index) =>
      index >= start && index < end && isContent(line) && leadingSpaces(line) <= indent,
  );
  return next === -1 ? end : next;
}

function childOf(lines: readonly string[], block: Block, key: string) {
  const first = lines.findIndex(
    (line, index) =>
      index >= block.start &&
      index < block.end &&
      isContent(line) &&
      leadingSpaces(line) > block.indent,
  );
  if (first === -1) {
    return undefined;
  }
  const indent = leadingSpaces(textOf(lines[first]));
  const index = lines.findIndex(
    (line, at) =>
      at >= first &&
      at < block.end &&
      isContent(line) &&
      leadingSpaces(line) === indent &&
      keyedValue(line, key) !== undefined,
  );
  if (index === -1) {
    return undefined;
  }
  const value = textOf(keyedValue(textOf(lines[index]), key));
  const start = index + 1;
  return {
    value,
    block: { start, end: blockEnd(lines, { start, end: block.end, indent }), indent },
  };
}

function yamlValue(lines: readonly string[], keys: readonly string[]): string | undefined {
  let block: Block = { start: 0, end: lines.length, indent: -1 };
  let value = '';
  for (const key of keys) {
    const child = childOf(lines, block, key);
    if (child === undefined) {
      return undefined;
    }
    ({ value, block } = child);
  }
  return value === '' ? undefined : value.replaceAll(QUOTES, '');
}

function pnpmDependency(lines: readonly string[], prefix: readonly string[], name: string) {
  return ['dependencies', 'devDependencies', 'optionalDependencies']
    .flatMap((section) => {
      const keys = [...prefix, section, name];
      return [yamlValue(lines, [...keys, 'version']), yamlValue(lines, keys)];
    })
    .find((value) => value !== undefined && VERSION.test(value.replace(PEER_SUFFIX, '')));
}

function pnpmLockVersion(text: string, request: Request): unknown {
  const lines = text.split(/\r?\n/u);
  const key = importerKey(request) || '.';
  const imported = pnpmDependency(lines, ['importers', key], request.name);
  const single = key === '.' ? pnpmDependency(lines, [], request.name) : undefined;
  return (imported ?? single)?.replace(PEER_SUFFIX, '');
}

function yarnSpecifiers(header: string): string[] {
  return header
    .slice(0, -1)
    .split(',')
    .map((specifier) => specifier.trim().replaceAll(QUOTES, ''));
}

function yarnEntryVersion(lines: readonly string[], start: number): string | undefined {
  const end = blockEnd(lines, { start, end: lines.length, indent: 0 });
  const line = lines.slice(start, end).find((each) => /^\s+version:?\s/u.test(each));
  return line
    ?.trim()
    .replace(/^version:?\s+/u, '')
    .replaceAll(QUOTES, '');
}

function yarnLockVersion(text: string, { name, declared }: Request): unknown {
  const lines = text.split(/\r?\n/u);
  const entries = lines.flatMap((line, index) => {
    if (!isContent(line) || leadingSpaces(line) !== 0 || !line.trimEnd().endsWith(':')) {
      return [];
    }
    const ranges = yarnSpecifiers(line.trimEnd())
      .filter((specifier) => specifier.startsWith(`${name}@`))
      .map((specifier) => specifier.slice(name.length + 1).replace(/^npm:/u, ''));
    return ranges.length === 0 ? [] : [{ ranges, version: yarnEntryVersion(lines, index + 1) }];
  });
  const matched = entries.find(({ ranges }) => declared !== undefined && ranges.includes(declared));
  const versions = new Set(entries.map(({ version }) => version));
  return matched?.version ?? (versions.size === 1 ? [...versions][0] : undefined);
}

const READERS: readonly Reader[] = [
  { file: 'package-lock.json', read: packageLockVersion },
  { file: 'npm-shrinkwrap.json', read: packageLockVersion },
  { file: 'pnpm-lock.yaml', read: pnpmLockVersion },
  { file: 'yarn.lock', read: yarnLockVersion },
];

const LOCKFILES = READERS.map((reader) => reader.file);

function isLockRoot(directory: string): boolean {
  return (
    existsSync(path.join(directory, 'package.json')) &&
    firstFileIn(directory, LOCKFILES) !== undefined
  );
}

function lockRootOf(projectRoot: string): string | undefined {
  const ancestors = ancestorDirectories(path.resolve(projectRoot));
  const repositoryTop = ancestors.findIndex((directory) =>
    existsSync(path.join(directory, '.git')),
  );
  const searched = repositoryTop === -1 ? ancestors : ancestors.slice(0, repositoryTop + 1);
  return searched.find((directory) => isLockRoot(directory));
}

function readVersion(reader: Reader, request: Request): unknown {
  const text = readTextIfExists(path.join(request.lockRoot, reader.file));
  if (text === '') {
    return undefined;
  }
  try {
    return reader.read(text, request);
  } catch {
    return { kind: 'malformed-lockfile' };
  }
}

export function lockedVersion(
  projectRoot: string,
  name: string,
  declared: string | undefined,
): LockedVersion | undefined {
  const lockRoot = lockRootOf(projectRoot);
  if (lockRoot === undefined) {
    return undefined;
  }
  const request = { lockRoot, projectRoot: path.resolve(projectRoot), name, declared };
  for (const reader of READERS) {
    const version = readVersion(reader, request);
    if (typeof version === 'string' && VERSION.test(version)) {
      return { version, lockfile: reader.file };
    }
  }
  return undefined;
}
