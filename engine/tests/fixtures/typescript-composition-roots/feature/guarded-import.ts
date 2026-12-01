import { exit } from 'node:process';
import { env } from 'node:process';

export function early(): void {
  exit(1);
}

if (import.meta.main) {
  exit(0);
}

export const read = env.NODE_ENV;
