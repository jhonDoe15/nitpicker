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

it('runs a watchdog', (t, done) => {
  const limit = setTimeout(() => expect.fail('too slow'), 5000);
  ready();
  done();
});

it('defers with a value', async () => {
  const later = new Promise((resolve) => {
    setTimeout(() => resolve(ready()), 5);
  });
  expect(await later).toBe(true);
});

it('registers a slow plugin', async () => {
  const app = { after: run };
  await app.after(async () => {
    await tick(5);
  });
});

declare function wait(host: string): Promise<void>;

it('asks a function called wait', async () => {
  await Promise.all(['a'].map((host) => wait(host)));
});
