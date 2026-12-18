import { rm } from 'node:fs/promises';
import { setTimeout as delay } from 'node:timers/promises';
import {
  type BuildFiles,
  POLL_ATTEMPTS,
  SHARED_BUILD_DIRECTORY_ENVIRONMENT,
  acquireLock,
  pollInterval,
  readSettled,
  recordBuilt,
  recordFailure,
  sharedBuildFiles,
  unwrap,
} from './build-once.mts';

type AsyncBuild = () => Promise<string>;
type AsyncPause = (milliseconds: number) => Promise<unknown>;
type AsyncBuildOnceOptions = { directory?: string | undefined; pause?: AsyncPause };

export async function buildOnceAsync(
  key: string,
  build: AsyncBuild,
  {
    directory = process.env[SHARED_BUILD_DIRECTORY_ENVIRONMENT],
    pause = delay,
  }: AsyncBuildOnceOptions = {},
): Promise<string> {
  const files = sharedBuildFiles(directory, key);
  return files === undefined ? build() : buildOrWait(files, { build, pause });
}

async function buildOrWait(
  files: BuildFiles,
  { build, pause }: { build: AsyncBuild; pause: AsyncPause },
): Promise<string> {
  for (const attempt of POLL_ATTEMPTS) {
    const settled = readSettled(files);
    if (settled !== undefined) {
      return unwrap(settled);
    }
    if (acquireLock(files.lock)) {
      return buildLocked(files, build);
    }
    await pause(pollInterval(attempt));
  }
  throw new Error(`Timed out waiting for the shared build ${files.result}`);
}

async function buildLocked(files: BuildFiles, build: AsyncBuild): Promise<string> {
  try {
    const settled = readSettled(files);
    return settled === undefined ? await buildAndRecord(files, build) : unwrap(settled);
  } finally {
    await rm(files.lock, { force: true });
  }
}

async function buildAndRecord(files: BuildFiles, build: AsyncBuild): Promise<string> {
  try {
    return recordBuilt(files, await build());
  } catch (error) {
    recordFailure(files, error);
    throw error;
  }
}
