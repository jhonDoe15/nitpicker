import { createHash } from 'node:crypto';
import { type Dirent, lstatSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { byText } from '../../text-order/by-text.mts';

export const RUN_FILE_PREFIX = '.nitpicker-diff-';
const UNKNOWN_DIGEST = '';

const DIGEST_LENGTH = 22;

export function isRunFile(relative: string): boolean {
  return relative.split('/').some((segment) => segment.startsWith(RUN_FILE_PREFIX));
}

export function timeOf(file: string): number {
  return statSync(file, { throwIfNoEntry: false })?.mtimeMs ?? -1;
}

type Listed = { readonly entries: string[] } | { readonly kind: 'unreadable' };

function kindOf(base: string, entry: Dirent): string {
  if (entry.isDirectory()) {
    const full = path.resolve(base, entry.name);
    if (!full.startsWith(base + path.sep)) {
      return 'o';
    }
    return `d${String(lstatSync(full, { bigint: true }).ino)}:`;
  }
  if (entry.isSymbolicLink()) {
    return 'l';
  }
  return entry.isFile() ? 'f' : 'o';
}

function listedEntries(folder: string): Listed {
  const base = path.resolve(folder);
  try {
    const entries = readdirSync(base, { withFileTypes: true })
      .filter(({ name }) => !name.startsWith(RUN_FILE_PREFIX))
      .map((entry) => `${kindOf(base, entry)}${entry.name}`);
    return { entries };
  } catch {
    return { kind: 'unreadable' };
  }
}

function entryDigest(folder: string): string {
  const listed = listedEntries(folder);
  if (!('entries' in listed)) {
    return UNKNOWN_DIGEST;
  }
  return createHash('sha256')
    .update(listed.entries.toSorted(byText).join('\0'))
    .digest('base64url')
    .slice(0, DIGEST_LENGTH);
}

export function hasStampedEntries(folder: string, digest: string | undefined): boolean {
  return digest !== undefined && digest !== UNKNOWN_DIGEST && entryDigest(folder) === digest;
}

export type DigestStamp = {
  readonly folder: string;
  readonly time: number;
  readonly isSettled: boolean;
};

export function stampedDigest({ folder, time, isSettled }: DigestStamp): string {
  if (!isSettled) {
    return UNKNOWN_DIGEST;
  }
  const digest = entryDigest(folder);
  return timeOf(folder) === time ? digest : UNKNOWN_DIGEST;
}
