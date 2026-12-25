import { expect, it, vi } from 'vitest';
import { clock } from './clock';

declare function withServer(run: (url: string) => Promise<void>): Promise<void>;
declare const queue: { pause(partition: number): Promise<void>; size(): number };
declare const fake: { sleep(ms: number): Promise<void> };

const nap = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms)); // sleeps

it('sleeps inside a wrapper that holds the checks', async () => {
  await withServer(async () => {
    await new Promise((resolve) => setTimeout(resolve, 50)); // sleeps
    expect(queue.size()).toBe(1);
  });
});

it('waits for a helper through another helper', async () => {
  const settled = async () => {
    await nap(10);
  };
  await settled();
  expect(queue.size()).toBe(1);
});

it('delays by name', async () => {
  await clock.delayMs(10); // sleeps
  await queue.pause(2);
  await fake.sleep(10);
  expect(queue.size()).toBe(1);
});

it('fakes only the date', async (t) => {
  t.mock.timers.enable({ apis: ['Date'] });
  await clock.delayMs(10); // sleeps
  expect(queue.size()).toBe(1);
});
