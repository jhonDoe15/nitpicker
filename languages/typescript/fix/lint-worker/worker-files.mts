import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';

export type LintRequest = { readonly files: readonly string[] };
export type LintReply = {
  readonly status: number;
  readonly stdout: string;
  readonly stderr: string;
};

export const POLL_MS = 25;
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

export function readReply(file: string): LintReply {
  const reply = parseJson(readFileSync(file, 'utf8'));
  const status = fieldOf(reply, 'status');
  return {
    status: typeof status === 'number' ? status : 2,
    stdout: String(fieldOf(reply, 'stdout') ?? ''),
    stderr: String(fieldOf(reply, 'stderr') ?? ''),
  };
}

export function workerPid(directory: string): number | undefined {
  const file = workerPath(directory);
  const pid = existsSync(file) ? fieldOf(parseJson(readFileSync(file, 'utf8')), 'pid') : undefined;
  return typeof pid === 'number' ? pid : undefined;
}

function isZombie(pid: number): boolean {
  const stat = `/proc/${String(pid)}/stat`;
  if (!existsSync(stat)) {
    return false;
  }
  const text = readFileSync(stat, 'utf8');
  return text.slice(text.lastIndexOf(')') + 2, text.lastIndexOf(')') + 3) === 'Z';
}

export function isAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return !isZombie(pid);
  } catch (error) {
    return fieldOf(error, 'code') === 'EPERM';
  }
}

export function pause(milliseconds: number): Promise<void> {
  return new Promise((resolve) => {
    setTimeout(resolve, milliseconds);
  });
}
