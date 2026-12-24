import { existsSync } from 'node:fs';
import path from 'node:path';
import {
  ancestorDirectories,
  firstFileIn,
  readTextIfExists as untypedReadTextIfExists,
} from '../../../../shared/filesystem.mts';
import { leadingSpaces } from '../../../../shared/conventions/lines.mts';
import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import { blockEnd, isContent, QUOTES, yamlValue } from './yaml-lines.mts';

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
const PEER_SUFFIX = /\(.*$/u;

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

function pnpmDependency(lines: readonly string[], prefix: readonly string[], name: string) {
  return ['dependencies', 'devDependencies']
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

export function yarnSpecifiers(header: string): string[] {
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

export function repositoryFolders(from: string): string[] {
  const ancestors = ancestorDirectories(path.resolve(from));
  const top = ancestors.findIndex((directory) => existsSync(path.join(directory, '.git')));
  return top === -1 ? ancestors : ancestors.slice(0, top + 1);
}

export function lockRootOf(from: string, lockfiles: readonly string[]): string | undefined {
  return repositoryFolders(from).find(
    (directory) =>
      existsSync(path.join(directory, 'package.json')) &&
      firstFileIn(directory, lockfiles) !== undefined,
  );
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
  const lockRoot = lockRootOf(projectRoot, LOCKFILES);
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
