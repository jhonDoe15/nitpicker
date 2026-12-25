import { clock } from './clock';
import { setTimeout as pause } from 'node:timers/promises';
import { delay } from './delays';

function after(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms)); // sleeps
}

function soon() {
  return new Promise((resolve) => setTimeout(resolve, 5)); // sleeps
}

const listener = new Server(async () => {
  await new Promise((resolve) => setTimeout(resolve, 5));
});

t.beforeEach(async () => {
  await new Promise((resolve) => setTimeout(resolve, 5)); // sleeps
});

other.beforeEach(async () => {
  await new Promise((resolve) => setTimeout(resolve, 5));
});

it.extend({ slow: async () => new Promise((resolve) => setTimeout(resolve, 5)) });

jest.fn(async () => {
  await new Promise((resolve) => setTimeout(resolve, 5));
  expect(1).toBe(1);
});

mockImplementation(async () => {
  await new Promise((resolve) => setTimeout(resolve, 5));
  expect(1).toBe(1);
});

api.handler = async () => {
  await new Promise((resolve) => setTimeout(resolve, 5));
};

it('waits for a helper with a delay', async () => {
  await after(5);
  await after(0);
  await soon();
  soon().catch(report);
});

it('joins what it kept', async () => {
  const started = clock.sleep(10); // sleeps
  await Promise.all([started]);
});

it('keeps a timer and never waits for it', () => {
  const started = clock.sleep(10);
  run(started);
});

it('pauses and names no sleep', () => {
  clock.pause(10);
  queue[0].sleep(10);
  clock.sleep(0);
  Bun.sleep(10);
  nap(10);
});

it('checks in a timer', (t, done) => {
  globalThis.setTimeout(done, 5); // sleeps
  setTimeout(() => done(), 5); // sleeps
  setTimeout(() => done(error), 5);
  setTimeout(() => assert.fail('late'), 5);
  setTimeout(done, 0);
});

it('has no done', () => {
  setTimeout(() => expect(1).toBe(1), 5);
});

it('loops to a condition', async () => {
  for (let index = 0; index < 3 && !ready(); index += 1) {
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
  do {
    await new Promise((resolve) => setTimeout(resolve, 5));
  } while (!ready());
});

await new Promise((resolve) => setTimeout(resolve, 5)); // sleeps
for (const step of steps) {
  await new Promise((resolve) => setTimeout(resolve, 5)); // sleeps
}

setTimeout(() => expect(1).toBe(1), 5);

export default async function () {
  await new Promise((resolve) => setTimeout(resolve, 5)); // sleeps
}

function later() {
  const ms = 5;
  return new Promise((resolve) => setTimeout(resolve, ms)); // sleeps
}

const short = () => clock.sleep(10);

function sleep(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms)); // sleeps
}

it('takes the rarer paths', async () => {
  await later();
  run(later);
  short();
  await new Promise(async (resolve) => {
    await new Promise((inner) => setTimeout(inner, 5)); // sleeps
    resolve();
  });
  handlers[kind](async () => {
    await new Promise((resolve) => setTimeout(resolve, 5));
  });
  factory[kind](async () => {
    await new Promise((resolve) => setTimeout(resolve, 5)); // sleeps
    (() => 1)();
    expect(1).toBe(1);
  });
  clock.sleep(10)[step]();
  await Promise[kind]([clock.sleep(10)]);
  makeClock().sleep(10);
  clock['slee' + 'p'](10);
  clock.sleep(unknown);
  await Promise.all([delay(unknown)]);
  await Promise.all([delay(5)]); // sleeps
  await Promise.all([sleep(5)]);
  await new Promise(run);
  await new Promise((resolve) => setTimeout(other, 5));
  await new Promise((resolve) => setTimeout(resolve, 5), 1); // sleeps
});

await later();

function lonely() {
  return new Promise((resolve) => setTimeout(resolve, 5)); // sleeps
}

run(lonely);
await lonely();

it('returns its sleep', () => clock.sleep(10)); // sleeps

it('waits on a queue', async () => {
  await queue.wait(5);
});

it('keeps a sleep in names that hold each other', () => {
  var first = clock.sleep(10);
  var second = first;
  var first = second;
});
