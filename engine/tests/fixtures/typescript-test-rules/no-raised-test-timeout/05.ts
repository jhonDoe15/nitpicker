it('runs', () => {}, 10_000);
it('retries', { retry: 2 }, () => {});
it.each([1, 2])('case %s', () => {}, 20_000);
beforeAll(() => setup(), 10_000);
setTimeout(() => done(), 60_000);
vi.setConfig({ testTimeout: 5000, sequence: { shuffle: true } });
const LIMIT = 5 * 1000;
test('limit', async () => {}, LIMIT);
