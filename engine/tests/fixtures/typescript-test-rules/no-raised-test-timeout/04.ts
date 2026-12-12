vi.setConfig({ testTimeout: 30_000, hookTimeout: 30_000, teardownTimeout: 20_000, sequence: { shuffle: true } });
vi.setConfig({ testTimeout: LIMIT });
jest.setTimeout(20_000);
jest.setTimeout(LIMIT);

describe('suite', function () {
  this.timeout(20_000);
  it('chained', function () {
    this.timeout(30_000);
  });
});
it('registered', () => {}).timeout(40_000);
