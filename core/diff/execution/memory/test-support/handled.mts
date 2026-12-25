import { expect } from 'vitest';
import type { BrokerSemaphore } from '../../../../../shared/processes/memory/memory-lease.mts';

const MORE_THAN_ANY_LEDGER = 1_000_000;

export async function earlierRequestsHandled(memory: BrokerSemaphore): Promise<void> {
  expect(await memory.tryAcquire(MORE_THAN_ANY_LEDGER, () => undefined)).toBeUndefined();
}
