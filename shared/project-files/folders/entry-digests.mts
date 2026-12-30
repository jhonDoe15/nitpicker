import { createHash } from 'node:crypto';
import { type Dirent, lstatSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { isAbsent } from '../../filesystem.mts';
import { insideFolder } from '../../paths/contained-path.mts';
import { byText } from '../../text-order/by-text.mts';

export const RUN_FILE_PREFIX = '.nitpicker-diff-';
const UNKNOWN_DIGEST = '';
const NO_TIME = -1;
const FOLDER_MARK = /^d\d+:/u;

const COARSE_RACY_WINDOW_MS = 1000;
const FINE_RACY_WINDOW_MS = 50;
const WHOLE_SECOND_MS = 1000;
const DIGEST_LENGTH = 22;

export function isRunFile(relative: string): boolean {
  return (
    relative.includes(RUN_FILE_PREFIX) &&
    relative.split('/').some((segment) => segment.startsWith(RUN_FILE_PREFIX))
  );
}

export function timeOf(file: string): number {
  try {
    return statSync(file, { throwIfNoEntry: false })?.mtimeMs ?? NO_TIME;
  } catch (error) {
    if (isAbsent(error)) {
      return NO_TIME;
    }
    throw error;
  }
}

function racyWindowOf(time: number): number {
  return time % WHOLE_SECOND_MS === 0 ? COARSE_RACY_WINDOW_MS : FINE_RACY_WINDOW_MS;
}

/** Waits until a change of `top` shows in its time, and returns the time from which a listing may start. */
export function settledTime(top: string): number {
  Atomics.wait(
    new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT)),
    0,
    0,
    racyWindowOf(timeOf(top)) + 1,
  );
  return Date.now();
}

export function isRacy(time: number, stampedAt: number): boolean {
  return time >= stampedAt - racyWindowOf(time);
}

type Listed = { readonly entries: string[] } | { readonly kind: 'unreadable' };

function kindOf(base: string, entry: Dirent): string {
  if (entry.isDirectory()) {
    return `d${String(lstatSync(insideFolder(base, entry.name, 'folder entry'), { bigint: true }).ino)}:`;
  }
  if (entry.isSymbolicLink()) {
    return 'l';
  }
  return entry.isFile() ? 'f' : 'o';
}

function listedEntries(folder: string, read?: readonly Dirent[]): Listed {
  const base = path.resolve(folder);
  try {
    const entries = (read ?? readdirSync(base, { withFileTypes: true }))
      .filter(({ name }) => !name.startsWith(RUN_FILE_PREFIX))
      .map((entry) => `${kindOf(base, entry)}${entry.name}`);
    return { entries };
  } catch {
    return { kind: 'unreadable' };
  }
}

export function folderMarks(folder: string): string[] {
  const listed = listedEntries(folder);
  return 'entries' in listed ? listed.entries.filter((entry) => FOLDER_MARK.test(entry)) : [];
}

export function nameOfMark(mark: string): string {
  return mark.replace(FOLDER_MARK, '');
}

function entryDigest(folder: string, read?: readonly Dirent[]): string {
  const listed = listedEntries(folder, read);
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
  /** The entries of the folder if they were read since the listing began, so that a later change shows in its time. */
  readonly entries?: readonly Dirent[] | undefined;
};

export function stampedDigest({ folder, time, isSettled, entries }: DigestStamp): string {
  if (!isSettled) {
    return UNKNOWN_DIGEST;
  }
  const digest = entryDigest(folder, entries);
  return timeOf(folder) === time ? digest : UNKNOWN_DIGEST;
}
