import {
  chmodSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { attempt, valueOr } from '../../../shared/values/attempt/attempt.mts';
import { withWaitedLock } from '../file-lock.mts';

const DAY_MS = 24 * 60 * 60 * 1000;
const UNUSED_AFTER_MS = 14 * DAY_MS;
const GONE_AFTER_MS = DAY_MS;
const SOURCE_FILE = 'source-folder';
const LOCK_TIMEOUT_MS = 5000;
const OWNER_DIR = 0o700;
const OWNER_FILE = 0o600;
const REMOVAL_RETRIES = 10;
const REMOVAL_RETRY_DELAY_MS = 100;
export const PROJECT_FOLDER = /^[0-9a-f]{16}$/u;
const RETIRED_SUFFIX = '.unused';
const RETIRED_FOLDER = /^[0-9a-f]{16}\.unused$/u;

export type AgedFolderOptions = {
  readonly describe: string;
  readonly now?: Date | undefined;
  readonly requireLock?: boolean | undefined;
  readonly isActive?: ((folder: string) => boolean) | undefined;
  readonly afterRetire?: ((source: string) => void) | undefined;
};

export function unlockTree(folder: string): void {
  const pending = [folder];
  for (const current of pending) {
    const stat = lstatSync(current, { throwIfNoEntry: false });
    if (stat === undefined || stat.isSymbolicLink()) {
      continue;
    }
    if (!stat.isDirectory()) {
      attempt(() => {
        chmodSync(current, OWNER_FILE);
      });
      continue;
    }
    attempt(() => {
      chmodSync(current, OWNER_DIR);
    });
    attempt(() => {
      for (const entry of readdirSync(current, { withFileTypes: true })) {
        if (!entry.isSymbolicLink()) {
          pending.push(path.join(current, entry.name));
        }
      }
    });
  }
}

function touch(folder: string, source: string, now: Date): void {
  mkdirSync(folder, { recursive: true, mode: OWNER_DIR });
  writeFileSync(path.join(folder, SOURCE_FILE), source);
  utimesSync(folder, now, now);
}

function sourceOf(folder: string): string | undefined {
  return valueOr(() => readFileSync(path.join(folder, SOURCE_FILE), 'utf8'), undefined);
}

function isUnused(folder: string, now: number, isActive: AgedFolderOptions['isActive']): boolean {
  const unusedFor = now - statSync(folder).mtimeMs;
  if (unusedFor <= GONE_AFTER_MS) {
    return false;
  }
  const source = sourceOf(folder);
  const isGone = source !== undefined && !existsSync(source);
  return (isGone || unusedFor > UNUSED_AFTER_MS) && isActive?.(folder) !== true;
}

function eachFolder(root: string, name: RegExp, operation: (folder: string) => void): void {
  for (const entry of readdirSync(root).filter((candidate) => name.test(candidate))) {
    attempt(() => {
      operation(path.join(root, entry));
    });
  }
}

function retireFolder(retired: string, afterRetire: AgedFolderOptions['afterRetire']): void {
  const source = sourceOf(retired);
  unlockTree(retired);
  rmSync(retired, {
    recursive: true,
    force: true,
    maxRetries: REMOVAL_RETRIES,
    retryDelay: REMOVAL_RETRY_DELAY_MS,
  });
  if (source !== undefined && existsSync(source)) {
    afterRetire?.(source);
  }
}

export function useAgedFolder(
  folder: string,
  source: string,
  { describe, now = new Date(), requireLock = false, isActive, afterRetire }: AgedFolderOptions,
): boolean {
  const root = path.dirname(folder);
  const prepared = attempt(() => {
    mkdirSync(root, { recursive: true, mode: OWNER_DIR });
  });
  if (!prepared.ok) {
    return false;
  }
  const marked = attempt(() => {
    withWaitedLock(
      path.join(root, 'folders.lock'),
      { timeoutMs: LOCK_TIMEOUT_MS, describe },
      () => {
        touch(folder, source, now);
        eachFolder(root, PROJECT_FOLDER, (other) => {
          if (isUnused(other, now.getTime(), isActive)) {
            renameSync(other, `${other}${RETIRED_SUFFIX}`);
          }
        });
      },
    );
  });
  if (!marked.ok) {
    if (requireLock) {
      return false;
    }
    const touched = attempt(() => {
      touch(folder, source, now);
    });
    if (!touched.ok) {
      return false;
    }
  }
  eachFolder(root, RETIRED_FOLDER, (retired) => {
    retireFolder(retired, afterRetire);
  });
  return true;
}
