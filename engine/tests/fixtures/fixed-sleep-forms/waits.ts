import { expect, it, test } from 'vitest';
import { act } from '@testing-library/react';
import * as clock from './clock';
import { sleepMs } from './clock';

declare const Bun: { sleep(ms: number): Promise<void> };
declare const queue: { start(): Promise<void>; size(): number; save(): void };

const nap = (ms: number): Promise<void> =>
  new Promise((resolve) => setTimeout(resolve, ms)); // sleeps

function settle(): Promise<void> {
  return new Promise((resolve) => { // sleeps
    setTimeout(resolve, 50);
  });
}

it('calls a helper that returns the timer', async () => {
  queue.save();
  await nap(50);
  expect(queue.size()).toBe(1);
});

it('calls a helper with a fixed time', async () => {
  queue.save();
  await settle();
  expect(queue.size()).toBe(1);
});

it('waits next to other work', async () => {
  await Promise.all([queue.start(), new Promise((resolve) => setTimeout(resolve, 50))]); // sleeps
  expect(queue.size()).toBe(1);
});

it('keeps the timer first', async () => {
  const waited = new Promise((resolve) => setTimeout(resolve, 50)); // sleeps
  queue.save();
  await waited;
  expect(queue.size()).toBe(1);
});

it('returns the timer', () => {
  queue.save();
  return new Promise((resolve) => setTimeout(resolve, 50)).then(() => { // sleeps
    expect(queue.size()).toBe(1);
  });
});

test('checks in a timer', (done: () => void) => {
  queue.save();
  setTimeout(() => { // sleeps
    expect(queue.size()).toBe(1);
    done();
  }, 50);
});

it('uses the sleep of a library', async () => {
  queue.save();
  await Bun.sleep(50); // sleeps
  await clock.sleep(50); // sleeps
  await sleepMs(50); // sleeps
  expect(queue.size()).toBe(1);
});

it('wraps the sleep for the renderer', async () => {
  await act(async () => {
    queue.save();
    await new Promise((resolve) => setTimeout(resolve, 50)); // sleeps
  });
  expect(queue.size()).toBe(1);
});
