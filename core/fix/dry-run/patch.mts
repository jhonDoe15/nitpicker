import {
  spawnSync,
  type SpawnSyncOptionsWithBufferEncoding,
  type SpawnSyncReturns,
} from 'node:child_process';
import {
  chmodSync,
  closeSync,
  mkdirSync,
  mkdtempSync,
  openSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { GIT_TIMEOUT_MS } from '../../../shared/processes/deadlines.mts';
import { containedPath } from '../tool-steps/paths/contained-path.mts';
import type { Change, FileState } from './journal-types.mts';

type Spawn = (
  command: string,
  args: readonly string[],
  options: SpawnSyncOptionsWithBufferEncoding,
) => SpawnSyncReturns<Buffer>;

const DIFFERENCES_STATUS = 1;
const PATCH_FILE = 'fix.patch';
const DIFF_ARGUMENTS = [
  '-c',
  'core.quotePath=false',
  'diff',
  '--no-index',
  '--binary',
  '--no-prefix',
  '--no-renames',
  '--no-color',
  '--no-ext-diff',
  '--no-textconv',
  'a',
  'b',
];

function place(target: string, entry: FileState | undefined): void {
  if (entry === undefined) {
    return;
  }
  mkdirSync(path.dirname(target), { recursive: true });
  writeFileSync(target, entry.bytes);
  chmodSync(target, entry.mode);
}

function stage(root: string, changes: readonly Change[]): void {
  mkdirSync(containedPath(root, 'a'));
  mkdirSync(containedPath(root, 'b'));
  for (const { name, before, after } of changes) {
    place(containedPath(root, `a/${name}`), before);
    place(containedPath(root, `b/${name}`), after);
  }
}

function diffOf(root: string, spawn: Spawn): Buffer {
  const patch = containedPath(root, PATCH_FILE);
  const output = openSync(patch, 'w');
  let result: SpawnSyncReturns<Buffer>;
  try {
    result = spawn('git', DIFF_ARGUMENTS, {
      cwd: root,
      timeout: GIT_TIMEOUT_MS,
      stdio: ['ignore', output, 'pipe'],
    });
  } finally {
    closeSync(output);
  }
  if (result.error !== undefined) {
    throw result.error;
  }
  if (result.status !== 0 && result.status !== DIFFERENCES_STATUS) {
    throw new Error(`git diff failed while building fix.patch: ${result.stderr.toString('utf8')}`);
  }
  return readFileSync(patch);
}

export function unifiedPatch(changes: readonly Change[], spawn: Spawn = spawnSync): Buffer {
  if (changes.length === 0) {
    return Buffer.alloc(0);
  }
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-fix-patch-'));
  try {
    stage(root, changes);
    return diffOf(root, spawn);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}
