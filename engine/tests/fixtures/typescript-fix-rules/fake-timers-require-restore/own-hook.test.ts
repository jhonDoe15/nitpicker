import { describe, it, vi } from 'vitest';

describe('declared hook', () => {
  const afterEach = (run: () => void) => run();
  vi.useFakeTimers();
  it('works', () => {});
});

describe('shadowed subject', () => {
  const vi = { useFakeTimers() {} };
  vi.useFakeTimers();
});

it('crlf and wide characters', () => {
  vi.useFakeTimers();
});
