it('raised test timeout', () => {}, 20_000);
it('disabled', () => {}, 0);
beforeAll(async () => {}, 5 * 60 * 1000);
afterEach(() => {}, -1);
describe('suite', { timeout: 20_000 }, () => {});
it.concurrent('fast', async () => {}, 11_000);
