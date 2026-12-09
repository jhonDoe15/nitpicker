import { jest } from '@jest/globals';
import { vi } from 'vitest';
jest.retryTimes(3);
function setup() { jest.retryTimes(1) }
const o = {
  retry: 2,
  /* keep */ retries: 3,
};
vi.setConfig({
  retry: 2,
  timeout: 5,
});
vi.setConfig({ retry: 2, timeout: 5 });
vi.setConfig({ timeout: 5, retry: 2 });
vi.setConfig({ timeout: 5, retry: 2, });
vi.setConfig({
  timeout: 5,
  retry: 2
});
vi.setConfig({ retry: 2 /* x */ });
vi.setConfig({ retry: 2, // x
  timeout: 1 });
vi.setConfig({ retry: 2 } as any);
vi.setConfig({ get retry() { return 2 } });
vi.setConfig({ retry() {} });
vi.setConfig({ ['retry']: 2 });
vi.setConfig({ 'retry': 2 });
vi.setConfig({ retries: 2 }, { retries: 3 });
foo({ retry: 2 });
jest.retryTimes(2)
;[1].forEach(x => x)
