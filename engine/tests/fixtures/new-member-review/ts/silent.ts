import type { Status } from './types';

declare function ready(): boolean;
declare function prepare(): void;
declare function settle(): void;

export function alreadyNarrowed(order: { status: Status }): number {
  if ((order.status === 'open' || order.status === 'paid') && ready()) {
    if (order.status === 'open') return 1;
    if (order.status === 'paid') return 2;
    return 0;
  }
  return 3;
}

export function narrowedConditional(status: Status): number {
  if ((status === 'open' || status === 'paid') && ready()) {
    return status === 'open' ? 1 : status === 'paid' ? 2 : 0;
  }
  return 3;
}

export function kept(status: Status): Status {
  if (status === 'open') {
    prepare();
  } else if (status === 'paid') {
    settle();
  }
  return status;
}
