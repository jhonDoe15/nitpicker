const FIXTURE_TIMEOUT_MS = 300_000;
const OPTIONS = { timeout: 60_000, retry: 1 };

it('named constant', () => {}, FIXTURE_TIMEOUT_MS);
it('named options', OPTIONS, () => {});
it('unknown timeout', () => {}, Number(process.env.SLOW_TIMEOUT));
it('options with a hook key', { timeout: 20_000, retry: 2 }, () => {});
beforeEach(() => {}, { timeout: 30_000 });
