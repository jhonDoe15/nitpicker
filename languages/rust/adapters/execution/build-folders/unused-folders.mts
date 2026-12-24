import { mkdirSync, readdirSync, renameSync, rmSync, statSync, utimesSync } from 'node:fs';
import path from 'node:path';
import { withWaitedLock } from '../../../../../core/tooling/file-lock.mts';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';

const DAY_MS = 24 * 60 * 60 * 1000;
const UNUSED_AFTER_MS = 14 * DAY_MS;
const LOCK_TIMEOUT_MS = 5000;
const OWNER_ONLY = 0o700;
const PROJECT_FOLDER = /^[0-9a-f]{16}$/u;
const RETIRED_SUFFIX = '.unused';
const RETIRED_FOLDER = /^[0-9a-f]{16}\.unused$/u;

function touch(folder: string): void {
  mkdirSync(folder, { recursive: true, mode: OWNER_ONLY });
  const now = new Date();
  utimesSync(folder, now, now);
}

function retire(root: string, now: number): void {
  for (const name of readdirSync(root).filter((entry) => PROJECT_FOLDER.test(entry))) {
    const folder = path.join(root, name);
    if (now - statSync(folder).mtimeMs > UNUSED_AFTER_MS) {
      renameSync(folder, `${folder}${RETIRED_SUFFIX}`);
    }
  }
}

function removeRetired(root: string): void {
  for (const name of readdirSync(root).filter((entry) => RETIRED_FOLDER.test(entry))) {
    rmSync(path.join(root, name), { recursive: true, force: true });
  }
}

/**
 * Marks the project's build folder as used now, and removes the build folders beside it that no run
 * used for two weeks. The lock keeps a folder that another process is about to use: it is either
 * marked before the age is read, or made again after the old one was renamed.
 */
export function useProjectFolder(folder: string): void {
  const root = path.dirname(folder);
  mkdirSync(root, { recursive: true, mode: OWNER_ONLY });
  const marked = attempt(() => {
    withWaitedLock(
      path.join(root, 'folders.lock'),
      { timeoutMs: LOCK_TIMEOUT_MS, describe: 'the Rust build folders are in use' },
      () => {
        touch(folder);
        attempt(() => {
          retire(root, Date.now());
        });
      },
    );
  });
  if (!marked.ok) {
    touch(folder);
  }
  attempt(() => {
    removeRetired(root);
  });
}
