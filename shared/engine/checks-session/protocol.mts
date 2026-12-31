import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { serving, waitUntil } from '../module/session/session-launch.mts';

export const CHECKS_SESSION_VARIABLE = 'NITPICKER_ENGINE_CHECKS';
export const BINARY_FILE = 'binary';
export const FAILED_FILE = 'failed';
const READY_FILE = 'session.json';
const SEEN_FILE = 'seen';
const READY_WAIT_MS = 5000;

function started(folder: string): boolean {
  return (
    existsSync(path.join(folder, READY_FILE)) ||
    existsSync(path.join(folder, FAILED_FILE)) ||
    existsSync(path.join(folder, SEEN_FILE))
  );
}

export function ready(folder: string): boolean {
  waitUntil(() => started(folder), READY_WAIT_MS);
  if (!started(folder) && existsSync(folder)) {
    writeFileSync(path.join(folder, FAILED_FILE), '');
  }
  const isServing = serving(folder);
  if (isServing) {
    writeFileSync(path.join(folder, SEEN_FILE), '');
  }
  return isServing;
}
