import {
  existsSync,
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
import { withWaitedLock } from '../../../../../core/tooling/file-lock.mts';
import { attempt, valueOr } from '../../../../../shared/values/attempt/attempt.mts';

const DAY_MS = 24 * 60 * 60 * 1000;
const UNUSED_AFTER_MS = 14 * DAY_MS;
const GONE_AFTER_MS = DAY_MS;
const SOURCE_FILE = 'source-folder';
const LOCK_TIMEOUT_MS = 5000;
const OWNER_ONLY = 0o700;
const PROJECT_FOLDER = /^[0-9a-f]{16}$/u;
const RETIRED_SUFFIX = '.unused';
const RETIRED_FOLDER = /^[0-9a-f]{16}\.unused$/u;

function touch(folder: string, source: string, now: Date): void {
  mkdirSync(folder, { recursive: true, mode: OWNER_ONLY });
  writeFileSync(path.join(folder, SOURCE_FILE), source);
  utimesSync(folder, now, now);
}

function isUnused(folder: string, now: number): boolean {
  const source = valueOr(() => readFileSync(path.join(folder, SOURCE_FILE), 'utf8'), undefined);
  const isGone = source !== undefined && !existsSync(source);
  return now - statSync(folder).mtimeMs > (isGone ? GONE_AFTER_MS : UNUSED_AFTER_MS);
}

function eachFolder(root: string, name: RegExp, operation: (folder: string) => void): void {
  for (const entry of readdirSync(root).filter((candidate) => name.test(candidate))) {
    attempt(() => {
      operation(path.join(root, entry));
    });
  }
}

/**
 * Marks the build folder of the project at `source` as used now, and removes the build folders
 * beside it that no run used for two weeks, or for a day when their project or checkout is gone.
 * The lock keeps a folder that another process is about to use: it is either marked before the age
 * is read, or made again after the old one was renamed.
 */
export function useProjectFolder(folder: string, source: string, now = new Date()): void {
  const root = path.dirname(folder);
  mkdirSync(root, { recursive: true, mode: OWNER_ONLY });
  const marked = attempt(() => {
    withWaitedLock(
      path.join(root, 'folders.lock'),
      { timeoutMs: LOCK_TIMEOUT_MS, describe: 'the Rust build folders are in use' },
      () => {
        touch(folder, source, now);
        eachFolder(root, PROJECT_FOLDER, (other) => {
          if (isUnused(other, now.getTime())) {
            renameSync(other, `${other}${RETIRED_SUFFIX}`);
          }
        });
      },
    );
  });
  if (!marked.ok) {
    touch(folder, source, now);
  }
  eachFolder(root, RETIRED_FOLDER, (retired) => {
    rmSync(retired, { recursive: true, force: true });
  });
}
