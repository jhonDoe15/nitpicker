import { describe, expect, it } from 'vitest';
import { engineSettingOf, withEngineSetting } from './engine-setting.mts';

describe('the engine setting of a run', () => {
  it('keeps an unset engine apart from a setting that was never stored', () => {
    expect(engineSettingOf({ NITPICKER_ENGINE: 'off' })).toBe('off');
    expect(engineSettingOf({})).toBe('');
    expect(withEngineSetting({ NITPICKER_ENGINE: 'off' }, undefined)).toEqual({
      NITPICKER_ENGINE: 'off',
    });
  });

  it('gives a step the engine of the run, also when the run names none', () => {
    const environment = { HOME: '/home', NITPICKER_ENGINE: 'off' };

    expect(withEngineSetting(environment, '/custom/engine')).toEqual({
      HOME: '/home',
      NITPICKER_ENGINE: '/custom/engine',
    });
    expect(withEngineSetting(environment, '')).toEqual({ HOME: '/home', NITPICKER_ENGINE: '' });
  });
});
