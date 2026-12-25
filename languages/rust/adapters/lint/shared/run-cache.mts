import { createHash } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { withWaitedLock } from '../../../../../core/tooling/file-lock.mts';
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

function removeEarlierRuns(folder: string, run: string): void {
  for (const name of readdirSync(folder)) {
    if (!name.startsWith(run)) {
      rmSync(path.join(folder, name), { force: true });
    }
  }
}

export function onceInRun(
  context: RustContext,
  command: readonly string[],
  { runId, cwd }: { readonly runId: string; readonly cwd: string },
): ProcessResult {
  const folder = path.join(context.targetDirectory, FOLDER);
  mkdirSync(folder, { recursive: true });
  const run = hashOf(runId);
  const file = path.join(folder, `${run}-${hashOf(JSON.stringify([cwd, command]))}.json`);
  return withWaitedLock(
    `${file}.lock`,
    { timeoutMs: context.timeoutMs, describe: 'waiting for a shared cargo run' },
    () => {
      const earlier = stored(file);
      if (earlier !== undefined) {
        return earlier;
      }
      removeEarlierRuns(folder, run);
      const result = execute(context, command, { cwd });
      if (result.error === undefined && result.status !== null) {
        writeFileSync(`${file}.partial`, JSON.stringify(result));
        renameSync(`${file}.partial`, file);
      }
      return result;
    },
  );
}
