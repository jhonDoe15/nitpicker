import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fieldOf } from '../../values/readers.mts';
import { valueOr } from '../../values/attempt/attempt.mts';

const ZOMBIE = 'Z';
const PS_TIMEOUT_MS = 5000;

export type ProcessTable = {
  readonly platform: NodeJS.Platform;
  readonly read: (file: string) => string;
  readonly listed: (pid: number) => string;
};

const HOST: ProcessTable = {
  platform: process.platform,
  read: (file) => readFileSync(file, 'utf8'),
  listed: (pid) =>
    spawnSync('ps', ['-o', 'state=', '-p', String(pid)], {
      encoding: 'utf8',
      timeout: PS_TIMEOUT_MS,
    }).stdout,
};

export function isZombie(pid: number, table: ProcessTable = HOST): boolean {
  const text = valueOr(() => table.read(`/proc/${String(pid)}/stat`), '');
  return text.slice(text.lastIndexOf(')') + 2).startsWith(ZOMBIE);
}

export function isAlive(pid: number, table: ProcessTable = HOST): boolean {
  try {
    process.kill(pid, 0);
    return !isZombie(pid, table);
  } catch (error) {
    return fieldOf(error, 'code') === 'EPERM';
  }
}

export function hasEnded(pid: number, table: ProcessTable = HOST): boolean {
  if (!isAlive(pid, table)) {
    return true;
  }
  return (
    table.platform === 'darwin' && valueOr(() => table.listed(pid).trim().startsWith(ZOMBIE), false)
  );
}
