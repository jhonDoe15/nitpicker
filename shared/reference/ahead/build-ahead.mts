import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { TOOL_TIMEOUT_MS } from '../../processes/deadlines.mts';
import { GENERATOR, missingDataFiles, REFERENCE_DATA } from '../store.mts';
import type { BuildOptions } from '../typed/entry-types.mts';

type Ahead = {
  start(options?: Pick<BuildOptions, 'data' | 'generator'>): void;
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
  let build: Promise<void> | undefined;
  return {
    start({ data = REFERENCE_DATA, generator = GENERATOR } = {}) {
      if (missingDataFiles(data) && existsSync(generator)) {
        build = exited(generator);
      }
    },
    built() {
      return build ?? Promise.resolve();
    },
  };
}

export const referenceBuild = referenceAhead();
