import { fileURLToPath } from 'node:url';
import { describe, expect, it, vi } from 'vitest';
import { whenInvoked } from './when-invoked.mjs';

const MODULE_URL = new URL('when-invoked.mjs', import.meta.url).href;
const MODULE_FILE = fileURLToPath(MODULE_URL);

describe('whenInvoked', () => {
  it('runs main with the arguments when node started the module', () => {
    const main = vi.fn<(args: string[]) => number>().mockReturnValue(3);

    const result = whenInvoked(MODULE_URL, main, ['node', MODULE_FILE, '--check']);

    expect(result).toBe(3);
    expect(main).toHaveBeenCalledExactlyOnceWith(['--check']);
  });

  it.each([
    ['another file', ['node', fileURLToPath(import.meta.url)]],
    ['no file', ['node']],
  ])('leaves main alone when node started %s', (_case, argv) => {
    const main = vi.fn<(args: string[]) => void>();

    expect(whenInvoked(MODULE_URL, main, argv)).toBeUndefined();
    expect(main).not.toHaveBeenCalled();
  });
});
