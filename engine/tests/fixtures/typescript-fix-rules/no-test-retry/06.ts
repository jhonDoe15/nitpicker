import { test, vi } from "vitest";
vi.setConfig({ retry: 2 });
test("a", {
  retry: 2,
  timeout: 1,
}, () => {});
jest.retryTimes(2);
