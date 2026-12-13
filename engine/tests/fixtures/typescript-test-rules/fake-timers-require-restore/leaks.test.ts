import { vi } from 'vitest';

it('leaks', () => {
  vi.useFakeTimers();
  vi.stubEnv('MODE', 'x');
});
