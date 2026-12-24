import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../test-support/temp-projects.mts';
import { createCheckAnalyzer, createHygieneAnalyzers } from './analyzers.mts';
import { TEST_LAYERS_VARIABLE } from './layers/layer-reports.mts';

const project = useTempProjects('nitpicker-hygiene-analyzers-');

describe('the configuration hash of a check analyzer', () => {
  it('depends on the test layer reports when a folder of them is set', () => {
    const root = project({ 'layers/unit/lcov.info': 'SF:a.ts\n' });
    const hashWith = (environment: Readonly<Record<string, string>>) =>
      createHygieneAnalyzers('entry.mjs', environment).map((analyzer) =>
        analyzer.resolveConfigurationHash?.(root),
      );

    expect(hashWith({ [TEST_LAYERS_VARIABLE]: 'layers' })).not.toEqual(hashWith({}));
  });

  it('is fixed for a check that reads nothing from the environment', () => {
    const analyzer = createCheckAnalyzer({
      name: 'check',
      inputs: [],
      command: 'hygiene',
      runner: 'hygiene/runner.mjs',
      entryPath: 'entry.mjs',
      extraArguments: () => [],
    });

    expect(analyzer.resolveConfigurationHash).toBeUndefined();
  });
});
