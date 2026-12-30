import { describe, expect, it } from 'vitest';
import { diskReason } from './disk-reason.mts';

const REUSED = 'the next run reuses it';
const FILLED = 'the checks of this run may build or test in it';

describe('why a full check keeps its checkout on disk', () => {
  it.each([
    [{ cache: true, quick: true }, {}, 'typescript', REUSED],
    [{ cache: true, quick: true }, { RUNNER_ENVIRONMENT: 'self-hosted' }, 'typescript', REUSED],
    [
      { cache: true, quick: true },
      { RUNNER_ENVIRONMENT: 'github-hosted' },
      'typescript',
      undefined,
    ],
    [{ cache: false, quick: true }, {}, 'javascript', undefined],
    [{ cache: false, quick: false }, {}, 'typescript', FILLED],
    [{ cache: false, quick: true }, {}, 'rust', FILLED],
  ])('for %o with %o and the preset %s', (options, environment, preset, reason) => {
    expect(diskReason(options, environment, preset)).toBe(reason);
  });
});
