import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';

const ENGINE_TIMEOUT_MS = 60_000;

export const engine = findEngine(engineEnvironment());

export function thrownMessage(action: () => unknown): string {
  try {
    action();
  } catch (error) {
    return textOf(fieldOf(error, 'message'));
  }
  return '';
}

export function requestFileIn(folder: string, request: object): string {
  const requestFile = path.join(folder, 'request.json');
  writeFileSync(requestFile, JSON.stringify(request));
  return requestFile;
}

export function askEngine(command: string, folder: string, request: object): unknown {
  const requestFile = requestFileIn(folder, request);
  const output = execFileSync(String(engine), [command, '--request', requestFile], {
    encoding: 'utf8',
    timeout: ENGINE_TIMEOUT_MS,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  return JSON.parse(output);
}
