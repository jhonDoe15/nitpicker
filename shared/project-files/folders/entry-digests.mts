import { createHash } from 'node:crypto';
import { type Dirent, lstatSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { byText } from '../../text-order/by-text.mts';

export const RUN_FILE_PREFIX = '.nitpicker-diff-';
export const UNKNOWN_DIGEST = '';

const DIGEST_LENGTH = 22;

export function isRunFile(relative: string): boolean {
  return relative.split('/').some((segment) => segment.startsWith(RUN_FILE_PREFIX));
}

export function timeOf(file: string): number {
  return statSync(file, { throwIfNoEntry: false })?.mtimeMs ?? -1;
}

function kindOf(folder: string, entry: Dirent): string {
  if (entry.isDirectory()) {
    return `d${String(lstatSync(path.join(folder, entry.name), { bigint: true }).ino)}:`;
  }
  if (entry.isSymbolicLink()) {
    return 'l';
  }
  return entry.isFile() ? 'f' : 'o';
}

export function entryDigest(folder: string): string {
  try {
    const entries = readdirSync(folder, { withFileTypes: true })
      .filter(({ name }) => !name.startsWith(RUN_FILE_PREFIX))
      .map((entry) => `${kindOf(folder, entry)}${entry.name}`)
      .toSorted(byText);
    return createHash('sha256')
      .update(entries.join('\0'))
      .digest('base64url')
      .slice(0, DIGEST_LENGTH);
  } catch {
    return UNKNOWN_DIGEST;
  }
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
