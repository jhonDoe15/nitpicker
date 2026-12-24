import { describe, expect, it, vi } from 'vitest';
import { main } from './gen-rules.mjs';

describe('gen-rules on this repository', () => {
  it('finds the committed registries and data current', async () => {
    const write = vi.fn<(text: string) => void>();

    expect(await main(['--check'], { stderr: { write } })).toBe(0);
    expect(write).not.toHaveBeenCalled();
  });
});
