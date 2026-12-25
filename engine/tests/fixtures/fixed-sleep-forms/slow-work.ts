import { expect, it, vi } from 'vitest';

type Load = () => Promise<number>;
declare function cached(load: Load): Load;
declare function parse(options: { refine: (value: number) => Promise<boolean> }): Promise<number>;
declare const server: { use(handler: Load): void };
declare function ready(): boolean;

const nap = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));

it('hands over a slow callback', async () => {
  const load = cached(async () => {
    await new Promise((resolve) => setTimeout(resolve, 5));
    return 1;
  });
  expect(await Promise.all([load(), load()])).toEqual([1, 1]);
});

it('hands over a slow option', async () => {
  const value = await parse({
    refine: async (candidate) => {
      await new Promise((resolve) => setTimeout(resolve, 5 + (candidate % 3)));
      return true;
    },
  });
  expect(value).toBe(1);
});

it('hands over a slow function by name', async () => {
  const slow = async (): Promise<number> => {
    await nap(5);
    return 2;
  };
  expect(await cached(slow)()).toBe(2);
});

it('answers a request late', async () => {
  server.use(async () => {
    await nap(20);
    return 3;
  });
  const load = vi.fn(async () => {
    await nap(20);
    return 4;
  });
  expect(await cached(load)()).toBe(4);
});

it('gives up after a limit', async () => {
  const limit = new Promise<never>((_, reject) => setTimeout(() => reject(new Error('too late')), 1000));
  expect(await Promise.race([cached(async () => 5)(), limit])).toBe(5);
});

it('lets scheduled work run', async () => {
  await new Promise((resolve) => setTimeout(resolve));
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(ready()).toBe(true);
});
