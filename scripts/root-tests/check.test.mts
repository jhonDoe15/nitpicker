import { describe, expect, it, vi } from 'vitest';
import { checkExitCode } from '../check.mts';

function runner(failing: readonly string[], pins: readonly string[] = []) {
  const write = vi.fn<(text: string) => void>();
  return {
    write,
    runner: {
      passes: ({ name }: { readonly name: string }) => !failing.includes(name),
      pinProblems: () => pins,
      stderr: { write },
    },
  };
}

describe('npm run check', () => {
  it('passes when every step and every pin passes', () => {
    const { runner: passing, write } = runner([]);

    expect(checkExitCode([], {}, passing)).toBe(0);
    expect(write).not.toHaveBeenCalled();
  });

  it('names the unpinned actions and the steps that failed', () => {
    const { runner: failing, write } = runner(['self-gate'], ['ci.yml: pin a']);

    expect(checkExitCode([], {}, failing)).toBe(1);
    expect(write).toHaveBeenCalledExactlyOnceWith('check failed: ci.yml: pin a, self-gate\n');
  });
});
