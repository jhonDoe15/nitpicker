import { afterEach, describe, expect, it, vi } from 'vitest';
import { exportVariable } from './exported-variable.config.mts';

const NAME = 'NITPICKER_EXPORTED_VARIABLE_TEST';

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('exportVariable', () => {
  it('sets the variable and removes it again when it was not set before', () => {
    vi.stubEnv(NAME, undefined);

    const restore = exportVariable(NAME, 'exported');
    const during = process.env[NAME];
    restore();

    expect([during, process.env[NAME]]).toStrictEqual(['exported', undefined]);
  });

  it('puts back the value it replaced', () => {
    vi.stubEnv(NAME, 'before');

    const restore = exportVariable(NAME, 'exported');
    const during = process.env[NAME];
    restore();

    expect([during, process.env[NAME]]).toStrictEqual(['exported', 'before']);
  });
});
