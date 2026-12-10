import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { access } from 'node:fs/promises';
import path from 'node:path';
import { containedPath } from '../../../../core/fix/tool-steps/paths/contained-path.mts';
import { fieldOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';

export type LintRequest = { readonly files: readonly string[] };
export type LintReply = {
  readonly status: number;
  readonly stdout: string;
  readonly stderr: string;
};

const POLL_MS = 25;
const REQUEST = '.request.json';
const REPLY = '.reply.json';
const WORKER = 'worker.json';

export function requestPath(directory: string, id: string): string {
  return path.join(directory, `${id}${REQUEST}`);
}

export function replyPath(directory: string, id: string): string {
  return path.join(directory, `${id}${REPLY}`);
}

export function workerPath(directory: string): string {
  return path.join(directory, WORKER);
}

export function requestId(file: string): string | undefined {
  return file.endsWith(REQUEST) ? file.slice(0, -REQUEST.length) : undefined;
}

export function writeAtomically(file: string, value: unknown): void {
  const part = `${file}.part`;
  writeFileSync(part, JSON.stringify(value));
  renameSync(part, file);
}

export function readRequest(file: string): LintRequest {
  return { files: textsOf(fieldOf(parseJson(readFileSync(file, 'utf8')), 'files')) };
}

function textOf(value: unknown): string {
  return typeof value === 'string' ? value : '';
}

export function readReply(file: string): LintReply {
  const reply = parseJson(readFileSync(file, 'utf8'));
  const status = fieldOf(reply, 'status');
  return {
    status: typeof status === 'number' ? status : 2,
    stdout: textOf(fieldOf(reply, 'stdout')),
    stderr: textOf(fieldOf(reply, 'stderr')),
  };
}

export function workerPid(directory: string): number | undefined {
  const file = workerPath(directory);
  const pid = existsSync(file) ? fieldOf(parseJson(readFileSync(file, 'utf8')), 'pid') : undefined;
  return typeof pid === 'number' ? pid : undefined;
}

const PROC = '/proc';
const ZOMBIE = 'Z';

export function isZombie(pid: number): boolean {
  const stat = containedPath(PROC, path.join(String(pid), 'stat'));
  if (!existsSync(stat)) {
    return false;
  }
  const text = readFileSync(stat, 'utf8');
  const [, state] = text.slice(text.lastIndexOf(')')).split(' ');
  return state === ZOMBIE;
}

export function isAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return !isZombie(pid);
  } catch (error) {
    return fieldOf(error, 'code') === 'EPERM';
  }
}

export async function exists(file: string): Promise<boolean> {
  try {
    await access(file);
    return true;
  } catch (error) {
    if (fieldOf(error, 'code') === 'ENOENT') {
      return false;
    }
    throw error;
  }
}

export function pollUntil<Value>(check: () => Promise<Value | undefined>): Promise<Value> {
  return new Promise((resolve, reject) => {
    async function attempt(): Promise<void> {
      try {
        const value = await check();
        if (value === undefined) {
          setTimeout(() => void attempt(), POLL_MS);
        } else {
          resolve(value);
        }
      } catch (error) {
        reject(error instanceof Error ? error : new Error(String(error), { cause: error }));
      }
    }
    void attempt();
  });
}
