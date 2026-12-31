import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { TOOL_TIMEOUT_MS } from '../../processes/deadlines.mts';
import { GENERATOR, missingDataFiles, REFERENCE_DATA } from '../store.mts';
import type { BuildOptions } from '../typed/entry-types.mts';

type Sources = Pick<BuildOptions, 'data' | 'generator'>;

type Ahead = {
  allow(sources?: Sources): void;
  start(): void;
  built(): Promise<void>;
};

function exited(generator: URL): Promise<void> {
  const child = spawn(process.execPath, [fileURLToPath(generator), '--data'], {
    stdio: 'ignore',
    timeout: TOOL_TIMEOUT_MS,
  });
  return new Promise((resolve) => {
    child.once('error', () => {
      resolve();
    });
    child.once('close', () => {
      resolve();
    });
  });
}

function referenceAhead(): Ahead {
  let allowed: Sources | undefined;
  let build: Promise<void> | undefined;
  return {
    allow(sources = {}) {
      allowed = sources;
      build = undefined;
    },
    start() {
      if (allowed === undefined || build !== undefined) {
        return;
      }
      const { data = REFERENCE_DATA, generator = GENERATOR } = allowed;
      if (missingDataFiles(data) && existsSync(generator)) {
        build = exited(generator);
      }
    },
    built() {
      allowed = undefined;
      return build ?? Promise.resolve();
    },
  };
}

export const referenceBuild = referenceAhead();
