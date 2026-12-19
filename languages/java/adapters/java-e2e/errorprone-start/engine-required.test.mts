import { describe, expect, it, vi } from 'vitest';
import { skipWithoutEngine } from './engine-required.mts';

const NO_ENGINE = { NITPICKER_ENGINE: 'off' };

describe('skipWithoutEngine', () => {
  it('lets the test run when the engine binary is there', (context) => {
    const skip = vi.spyOn(context, 'skip').mockImplementation(() => undefined);

    skipWithoutEngine(context, { NITPICKER_ENGINE: process.execPath });

    expect(skip).toHaveBeenCalledTimes(0);
  });

  it('fails the CI run when the engine binary is missing', (context) => {
    const skip = vi.spyOn(context, 'skip').mockImplementation(() => undefined);

    expect(() => {
      skipWithoutEngine(context, { ...NO_ENGINE, CI: 'true' });
    }).toThrow(
      'The CI Java end-to-end run must have the engine binary: the start guards cannot check Error Prone without it.',
    );
    expect(skip).toHaveBeenCalledTimes(0);
  });

  it('skips the test outside CI when the engine binary is missing', (context) => {
    const skip = vi.spyOn(context, 'skip').mockImplementation(() => undefined);

    skipWithoutEngine(context, NO_ENGINE);

    expect(skip.mock.calls).toEqual([
      [
        true,
        'the engine binary is what keeps Error Prone from starting, so there is nothing to check without it',
      ],
    ]);
  });
});
