import { describe, expect, it } from 'vitest';
import type { FixSettings } from '../../core/fix/typed/fix-types.mts';
import { pythonFixSettings } from './entry.mts';

function settingsWith(config: unknown, headPolicy: unknown): FixSettings {
  return {
    repositoryRoot: '/repo',
    projectRoot: '/repo',
    baseRef: undefined,
    scope: undefined,
    allFiles: true,
    dryRun: false,
    config,
    headPolicy,
    selectedRules: [],
    executeFixCommand: () => undefined,
    writer: {
      projectRoot: '/repo',
      apply: () => ({ applied: [], changedMeanwhile: [], errors: [] }),
    },
    recipes: [],
  };
}

describe('pythonFixSettings', () => {
  it('keeps a config and head policy that are objects', () => {
    const settings = pythonFixSettings(
      settingsWith({ preset: 'python' }, { exclude: ['build/**'] }),
    );

    expect([settings.config, settings.headPolicy]).toEqual([
      { preset: 'python' },
      { exclude: ['build/**'] },
    ]);
  });

  it('reads a config or head policy that is not an object as empty', () => {
    const settings = pythonFixSettings(settingsWith(undefined, 'policy'));

    expect([settings.config, settings.headPolicy]).toEqual([{}, {}]);
  });
});
