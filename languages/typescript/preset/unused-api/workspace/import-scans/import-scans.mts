import { readEngineLinesSync } from '../../../../../../shared/engine/engine-rows.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { fieldOf, optionalText, parseJson } from '../../../../../../shared/values/readers.mts';
import { engineOutput, isListable } from '../../../structure/engine/engine-files.mts';
import { type Scanned, scannedText, textOf } from './scanned-text.mts';
import {
  IMPORT_SCANS_VARIABLE,
  type ScanEntry,
  type Stamp,
  entryOf,
  isCurrent,
  knownScans,
  recordScans,
  stampOf,
} from './shared-scans.mts';

export type Scans = ReadonlyMap<string, Scanned>;

const COMMAND = 'typescript-import-scan';

type EngineAnswer = ScanEntry | 'missing';

function answerOf(value: unknown): readonly [string, EngineAnswer] | undefined {
  const file = optionalText(fieldOf(value, 'file'));
  if (file === undefined) {
    return undefined;
  }
  if (fieldOf(value, 'missing') === true) {
    return [file, 'missing'];
  }
  const entry = entryOf(value);
  return entry === undefined ? undefined : [file, entry];
}

function engineScans(
  files: readonly string[],
  environment: Environment,
): Map<string, EngineAnswer> {
  const listed = files.map((file) => ({ path: file, display: file })).filter(isListable);
  const answers = engineOutput(COMMAND, { files: listed, environment }, (out) => {
    const read = new Map<string, EngineAnswer>();
    for (const answer of readEngineLinesSync(out, parseJson)) {
      const pair = answerOf(answer);
      if (pair !== undefined) {
        read.set(pair[0], pair[1]);
      }
    }
    return read;
  });
  return answers ?? new Map();
}

function nodeScan(file: string, stamp: Stamp): ScanEntry | undefined {
  const text = textOf(file);
  return text === undefined ? undefined : { file, ...stamp, ...scannedText(text) };
}

function freshScans(stale: ReadonlyMap<string, Stamp>, environment: Environment): ScanEntry[] {
  const answers = engineScans([...stale.keys()], environment);
  return [...stale].flatMap(([file, stamp]) => {
    const answer = answers.get(file);
    if (answer === 'missing') {
      return [];
    }
    const entry = answer ?? nodeScan(file, stamp);
    return entry === undefined ? [] : [entry];
  });
}

/**
 * The import scan of each file that exists, as `scannedText` reads it. Scans are kept per run: a file is scanned
 * again only when its size or modification time changed, and new scans come from the engine when it is there.
 */
export function importScans(
  files: readonly string[],
  environment: Environment = process.env,
): Scans {
  const folder = environment[IMPORT_SCANS_VARIABLE];
  const known = knownScans(folder);
  const current = new Map<string, Scanned>();
  const stale = new Map<string, Stamp>();
  for (const file of files) {
    const stamp = stampOf(file);
    const entry = known.get(file);
    if (stamp === undefined) {
      continue;
    }
    if (entry !== undefined && isCurrent(entry, stamp)) {
      current.set(file, entry);
    } else {
      stale.set(file, stamp);
    }
  }
  const fresh = stale.size === 0 ? [] : freshScans(stale, environment);
  recordScans(folder, fresh);
  for (const entry of fresh) {
    current.set(entry.file, entry);
  }
  return current;
}
