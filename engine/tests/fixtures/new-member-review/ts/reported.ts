import type { Status } from './types';

export function falsyGuard(status: Status | undefined): number {
  if (!status) return -1;
  if (status === 'open') return 1;
  if (status === 'paid') return 2;
  return 0; // falls here
}
