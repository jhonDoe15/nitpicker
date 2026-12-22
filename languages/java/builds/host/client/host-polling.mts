import { access, stat } from 'node:fs/promises';
import type { Stats } from 'node:fs';
import { setTimeout as sleep } from 'node:timers/promises';

export const POLL_MS = 25;

export function rounds(windowMs: number): readonly number[] {
  return Array.from(
    { length: Math.max(1, Math.ceil(windowMs / POLL_MS)) + 1 },
    (_, index) => index,
  );
}

export async function until(done: () => Promise<boolean>, timeoutMs: number): Promise<boolean> {
  const started = Date.now();
  for (const _round of rounds(timeoutMs)) {
    if (await done()) {
      return true;
    }
    if (Date.now() - started >= timeoutMs) {
      break;
    }
    await sleep(POLL_MS);
  }
  return false;
}

export async function hasFile(file: string): Promise<boolean> {
  try {
    await access(file);
    return true;
  } catch {
    return false;
  }
}

export async function modifiedAt(file: string): Promise<Stats | undefined> {
  try {
    return await stat(file);
  } catch {
    return undefined;
  }
}
