import { describe, expect, it } from 'vitest';
import { collectorSettings } from './collector-settings.mts';

const GIB = 1024 ** 3;

describe('the collector settings of tsgolint', () => {
  it('turn the collector off below three quarters of the memory', () => {
    expect(collectorSettings({}, 16 * GIB)).toEqual({ GOGC: 'off', GOMEMLIMIT: '12288MiB' });
    expect(collectorSettings({}, 1.5 * GIB)).toEqual({ GOGC: 'off', GOMEMLIMIT: '1152MiB' });
  });

  it.each([{ GOGC: '50' }, { GOMEMLIMIT: '2GiB' }])('leave the setting %o alone', (own) => {
    expect(collectorSettings(own, 16 * GIB)).toEqual({});
  });
});
