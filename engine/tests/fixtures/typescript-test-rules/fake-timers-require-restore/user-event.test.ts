import { describe, it, vi } from 'vitest';
import { userEvent } from '@testing-library/user-event';

describe('user event', () => {
  it('clicks', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout'] });
    try {
      await userEvent.click(document.body);
    } finally {
      vi.stubEnv('A', 'b');
      vi.stubGlobal('x', 1);
    }
  });
});
