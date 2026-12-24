import { expect, it } from 'vitest';

declare function ready(): boolean;
declare function run(load: () => Promise<void>): Promise<void>;

const tick = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

async function until(): Promise<void> {
  while (!ready()) {
    await tick(10);
  }
}

it('polls', async () => {
  await until();
  expect(ready()).toBe(true);
});

it('gives a helper a zero delay', async () => {
  await tick(0);
  expect(ready()).toBe(true);
});

it('asserts in a timer it does not wait for', () => {
  setTimeout(() => expect(ready()).toBe(true), 10);
});
