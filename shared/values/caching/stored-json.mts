import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { attempt, valueOr } from '../attempt/attempt.mts';
import { parseJson } from '../readers.mts';

/**
 * Reads a JSON file cache shared between processes. A missing, unreadable or malformed file reads
 * as undefined, so the caller computes the value again and stores it.
 */
export function storedJson(file: string): unknown {
  return valueOr(() => parseJson(readFileSync(file, 'utf8')), undefined);
}

/**
 * Writes to a per-process staging file and renames it, so parallel writers need no lock and a
 * reader never sees a partial file. A failed write leaves the cache as it was.
 */
export function storeJson(file: string, value: unknown): void {
  attempt(() => {
    mkdirSync(path.dirname(file), { recursive: true });
    const staging = `${file}.${String(process.pid)}`;
    writeFileSync(staging, JSON.stringify(value));
    renameSync(staging, file);
  });
}
