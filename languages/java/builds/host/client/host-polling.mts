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
  const started = performance.now();
  for (const round of rounds(timeoutMs)) {
    if (round > 0) {
      await sleep(POLL_MS);
    }
    if (await done()) {
      return true;
    }
    if (performance.now() - started >= timeoutMs) {
      break;
    }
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
  const [result] = await Promise.allSettled([stat(file)]);
  return result.status === 'fulfilled' ? result.value : undefined;
}
