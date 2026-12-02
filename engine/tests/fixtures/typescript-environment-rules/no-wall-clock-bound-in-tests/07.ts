it('waits for the timer', async () => {
  const start = performance.now();
  await sleep(100);
  expect(performance.now() - start).toBeGreaterThanOrEqual(100);
  expect(performance.now() - start >= 100).toBe(true);
  expect(performance.now() - start).toBeGreaterThanOrEqual(1000);
});
