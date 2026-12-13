import { vi } from 'vitest';
import sinon from 'sinon';

vi.useFakeTimers();
sinon.useFakeTimers();

beforeEach(() => {
  vi.unstubAllEnvs();
});

describe('flags', () => {
  beforeEach(vi.unstubAllGlobals);

  it('uses a stub', () => {
    vi.stubEnv('MODE', 'x');
    vi.stubGlobal('fetch', run);
  });
});

test('restores on the context', (t) => {
  vi.useFakeTimers();
  t.after(() => vi.useRealTimers());
});
