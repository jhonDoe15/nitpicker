import { expect, it, vi } from 'vitest';

const nap = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

it('advances a fake timer', async () => {
  vi.useFakeTimers();
  const waited = nap(50);
  vi.advanceTimersByTime(50);
  await waited;
  expect(1).toBe(1);
});
