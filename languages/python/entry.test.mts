import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../shared/test-support/temp-projects.mts';
import type { FixSettings } from '../../core/fix/typed/fix-types.mts';
import { entry, pythonFixSettings } from './entry.mts';

const projectWith = useTempProjects('nitpicker-python-entry-');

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

describe('configureAnalyzer', () => {
  const analyzers = entry.analyzers({ preset: 'python' }, {});

  function changes(index: number, file: string): boolean {
    const root = projectWith({ 'keep.txt': '' });
    const analyzer = analyzers[index];
    if (analyzer === undefined) {
      throw new Error('no analyzer');
    }
    const configured = entry.configureAnalyzer(analyzer, { preset: 'python' });
    const resolve = configured['resolveConfigurationHash'];
    if (typeof resolve !== 'function') {
      throw new TypeError('the analyzer has no resolveConfigurationHash');
    }
    const hash = (): unknown => Reflect.apply(resolve, undefined, [root]);
    const before = hash();
    writeFileSync(path.join(root, file), '[tool.x]\n');
    return hash() !== before;
  }

  it.each([
    ['ruff.toml', [true, false]],
    ['setup.cfg', [true, true]],
  ])('hashes %s for the analyzers that read it', (file, expected) => {
    expect([changes(0, file), changes(1, file)]).toEqual(expected);
  });
});
