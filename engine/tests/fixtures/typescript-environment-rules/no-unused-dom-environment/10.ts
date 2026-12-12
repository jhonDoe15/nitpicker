// @vitest-environment jsdom
const name = './dynamic';
it('loads', async () => {
  expect(await import(name)).toBeDefined();
});
