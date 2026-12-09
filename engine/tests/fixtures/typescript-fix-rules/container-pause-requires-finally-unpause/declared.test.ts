import { withPausedContainer } from './containers';

const container = { pause: async () => undefined, unpause: async () => undefined };
const other = { pause: async () => undefined, unpause: async () => undefined };

it('pauses then resumes', async () => {
  await container.pause();
  await expect(fetchData()).rejects.toThrow();
  await expect(fetchMore()).rejects.toThrow();
  await container.unpause();
});

it('pauses with work on the same line', async () => {
  await container.pause(); await probe();
  await container.unpause();
});

it('declares inside the paused work', async () => {
  await container.pause();
  const result = await probe();
  await container.unpause();
  expect(result).toBe(1);
});

it('returns inside the paused work', async () => {
  await container.pause();
  if (flag) return;
  await container.unpause();
});

it('has nothing between', async () => {
  await container.pause();
  await container.unpause();
});

it('unpauses another container', async () => {
  await container.pause();
  await probe();
  await other.unpause();
});

it('has a comment inside', async () => {
  await container.pause();
  await probe(); // waits
  await container.unpause();
});

it('is not awaited', async () => {
  container.pause();
  await probe();
  await container.unpause();
});

it('looks into nested functions only shallowly', async () => {
  await container.pause();
  await run(() => { return 1; });
  await run(function () { return arguments.length; });
  await container.unpause();
});

await other.pause();
await probe();
await other.unpause();
