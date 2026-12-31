import { createHash } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { acquireFileLock, withWaitedLock } from '../../../../../core/tooling/file-lock.mts';
import { containedPath } from '../../../../../shared/paths/contained-path.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { fieldOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { execute } from '../../execution/cargo-process.mts';
import type { ProcessResult, RustContext } from '../../rust-types.mts';

const FOLDER = 'nitpicker-shared-runs';
const HASH_LENGTH = 16;

function hashOf(text: string): string {
  return createHash('sha256').update(text).digest('hex').slice(0, HASH_LENGTH);
}

function stored(file: string): ProcessResult | undefined {
  return valueOr(() => {
    const value = parseJson(readFileSync(file, 'utf8'));
    return {
      status: Number(fieldOf(value, 'status')),
      stdout: textOf(fieldOf(value, 'stdout')),
      stderr: textOf(fieldOf(value, 'stderr')),
    };
  }, undefined);
}

function inFolder(folder: string, name: string): string {
  return containedPath(folder, name, { outside: (entry) => `${entry} leaves ${folder}` });
}

function removeEarlierRuns(folder: string, run: string): void {
  const earlier = readdirSync(folder).filter((name) => !name.startsWith(run));
  for (const name of earlier) {
    rmSync(inFolder(folder, name), { force: true });
  }
}

export type SharedCommand = {
  readonly wait: () => ProcessResult;
  readonly tryNow: () => ProcessResult | undefined;
};

export function sharedCommand(
  context: RustContext,
  command: readonly string[],
  { runId, cwd }: { readonly runId: string; readonly cwd: string },
): SharedCommand {
  const folder = path.join(context.targetDirectory, FOLDER);
  mkdirSync(folder, { recursive: true });
  const run = hashOf(runId);
  const file = inFolder(folder, `${run}-${hashOf(JSON.stringify([cwd, command]))}.json`);
  const partial = inFolder(folder, `${path.basename(file)}.partial`);
  const lockPath = `${file}.lock`;
  function runOnce(): ProcessResult {
    const earlier = stored(file);
    if (earlier !== undefined) {
      return earlier;
    }
    removeEarlierRuns(folder, run);
    const result = execute(context, command, { cwd });
    if (result.error === undefined && result.status !== null) {
      writeFileSync(partial, JSON.stringify(result));
      renameSync(partial, file);
    }
    return result;
  }
  return {
    wait: () =>
      withWaitedLock(
        lockPath,
        { timeoutMs: context.timeoutMs, describe: 'waiting for a shared cargo run' },
        runOnce,
      ),
    tryNow: () => {
      const lock = (context.acquireLock ?? acquireFileLock)(lockPath);
      if (!lock.acquired) {
        return undefined;
      }
      try {
        return runOnce();
      } finally {
        lock.release();
      }
    },
  };
}
