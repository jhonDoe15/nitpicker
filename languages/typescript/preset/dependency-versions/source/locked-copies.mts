import { readFileSync } from 'node:fs';
import path from 'node:path';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import { fieldOf, fieldsOf, optionalText } from '../../../../../shared/values/readers.mts';

type Reader = (text: string, library: string) => string[];

const RELEASE = String.raw`(\d+\.\d+\.\d+[^\s'":(_]*)`;

function everyMatch(pattern: string, text: string): string[] {
  return [...text.matchAll(new RegExp(pattern, 'gmu'))].map(([, version]) => String(version));
}

function entryVersion(entry: unknown, library: string): string[] {
  const version = optionalText(fieldOf(entry, 'version'));
  const name = fieldOf(entry, 'name') ?? library;
  return version === undefined || name !== library ? [] : [version];
}

function nestedVersions(owner: unknown, library: string): string[] {
  return Object.entries(fieldsOf(fieldOf(owner, 'dependencies'))).flatMap(([name, entry]) => [
    ...(name === library ? entryVersion(entry, library) : []),
    ...nestedVersions(entry, library),
  ]);
}

function packageLockCopies(text: string, library: string): string[] {
  const lock: unknown = JSON.parse(text);
  const packages = fieldOf(lock, 'packages');
  return packages === undefined
    ? nestedVersions(lock, library)
    : Object.entries(fieldsOf(packages))
        .filter(([key]) => `/${key}`.endsWith(`/node_modules/${library}`))
        .flatMap(([, entry]) => entryVersion(entry, library));
}

function pnpmLockCopies(text: string, library: string): string[] {
  return everyMatch(`^  ['"]?/?${escapeRegExp(library)}[@/]${RELEASE}`, text);
}

function yarnLockCopies(text: string, library: string): string[] {
  const specifier = `"?${escapeRegExp(library)}@[^\\n]*`;
  return everyMatch(`^${specifier}:\\r?\\n  version:? "?${RELEASE}`, text);
}

function bunLockCopies(text: string, library: string): string[] {
  return everyMatch(`\\[\\s*"${escapeRegExp(library)}@${RELEASE}"`, text);
}

const READERS: readonly (readonly [file: string, read: Reader])[] = [
  ['package-lock.json', packageLockCopies],
  ['npm-shrinkwrap.json', packageLockCopies],
  ['pnpm-lock.yaml', pnpmLockCopies],
  ['yarn.lock', yarnLockCopies],
  ['bun.lock', bunLockCopies],
];

export const LOCKFILES = READERS.map(([file]) => file);

export function lockedCopies(folder: string, library: string): string[] {
  for (const [file, read] of READERS) {
    try {
      const found = read(readFileSync(path.join(folder, file), 'utf8'), library);
      if (found.length > 0) {
        return found;
      }
    } catch {
      continue;
    }
  }
  return [];
}
