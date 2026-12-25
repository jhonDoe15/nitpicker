import { expect, it, vi } from 'vitest';
import * as store from './store';

declare function serve(handler: (request: { url: string }) => Promise<void>): Promise<void>;

class SlowStore {
  latest = async () => {
    await new Promise((resolve) => setTimeout(resolve, 5));
  };

  async get() {
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
}

async function* ticks() {
  await new Promise((resolve) => setTimeout(resolve, 5));
  yield 1;
}

const loaders = [async () => await new Promise((resolve) => setTimeout(resolve, 5))];
const slowly = (ms: number) => async () => {
  await new Promise((resolve) => setTimeout(resolve, ms));
};

it('checks a request and answers late', async () => {
  await serve(async (request) => {
    expect(request.url).toBe('/');
    await new Promise((resolve) => setTimeout(resolve, 5));
  });
  const late = vi.fn(async () => {
    await new Promise((resolve) => setTimeout(resolve, 5));
    expect(1).toBe(1);
  });
  await late();
});

it('pauses the code under test', async () => {
  await store.pause(5);
  await store.pauseUntil(5);
  await store.delayNext(5);
  await store.delaySeconds(5); // sleeps
});

it('gives up after a limit', (done) => {
  setTimeout(() => done(new Error('timed out')), 1000);
  store.open(done);
});

it('ends after a fixed time', (done) => {
  setTimeout(done, 50); // sleeps
});
