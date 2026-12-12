let redisContainer: { stop(): Promise<void> };

afterAll(async () => {
  await redisContainer.stop();
});

describe('shadowed', () => {
  afterAll(async () => {
    const teardownContainer = (value: unknown) => value;
    await redisContainer.stop();
  });
});
