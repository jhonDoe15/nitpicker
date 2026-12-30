import { realpathSync, rmSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import { constants as nodeConstants, tmpdir } from 'node:os';
import path from 'node:path';
import { runTemporaryFolder } from '../../shared/processes/run-folder/run-folder.mts';

type Tracked = string | (() => void);

const trackedPaths = new Set<Tracked>();
const handledSignals: readonly NodeJS.Signals[] = ['SIGINT', 'SIGTERM', 'SIGHUP'];
const handlerState = { installed: false };
const SIGNAL_EXIT_BASE = 128;
const REMOVAL_RETRIES = 5;

export function realTemporaryDirectory(): string {
  return realpathSync.native(tmpdir());
}

export function trackTemporaryPath<Entry extends Tracked>(filePath: Entry): Entry {
  installHandlers();
  trackedPaths.add(filePath);
  return filePath;
}

export function untrackTemporaryPath(filePath: Tracked): void {
  trackedPaths.delete(filePath);
}

export async function inTemporaryFolder<Result>(
  prefix: string,
  run: (folder: string) => Promise<Result>,
): Promise<Result> {
  const folder = await mkdtemp(path.join(runTemporaryFolder(), prefix));
  trackTemporaryPath(folder);
  try {
    return await run(folder);
  } finally {
    await rm(folder, { recursive: true, force: true });
    untrackTemporaryPath(folder);
  }
}

export function trackCleanup(cleanup: () => void): () => void {
  trackTemporaryPath(cleanup);
  return () => {
    untrackTemporaryPath(cleanup);
  };
}

export function removeTrackedTemporaryPaths(): void {
  for (const entry of [...trackedPaths].reverse()) {
    trackedPaths.delete(entry);
    if (typeof entry === 'string') {
      rmSync(entry, { force: true, recursive: true, maxRetries: REMOVAL_RETRIES });
    } else {
      entry();
    }
  }
}

function installHandlers(): void {
  if (handlerState.installed) {
    return;
  }
  handlerState.installed = true;
  process.on('exit', removeTrackedTemporaryPaths);
  for (const signal of handledSignals) {
    process.on(signal, () => {
      if (process.listenerCount(signal) === 1) {
        removeTrackedTemporaryPaths();
        process.exit(SIGNAL_EXIT_BASE + nodeConstants.signals[signal]);
      }
    });
  }
}
