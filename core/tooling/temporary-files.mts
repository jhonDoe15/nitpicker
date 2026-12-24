import { realpathSync, rmSync } from 'node:fs';
import { constants as nodeConstants, tmpdir } from 'node:os';

type Tracked = string | (() => void);

const trackedPaths = new Set();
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
    } else if (isCleanup(entry)) {
      entry();
    }
  }
}

function isCleanup(entry: unknown): entry is () => void {
  return typeof entry === 'function';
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
