import { describe, expect, it } from 'vitest';
import { analyzersOf } from '../../shared/values/analyzers.mts';
import { configureAnalyzers } from './configure-analyzers.mts';
import { presetAnalyzers } from './preset-analyzers.mts';

describe('a config that names a preset no language serves', () => {
  it('adds only the repository checks and leaves the analyzers as they are', () => {
    const config = { preset: 'cobol' };
    const analyzers = presetAnalyzers(config, undefined, {});
    const configured = configureAnalyzers(analyzers, config, {
      headPolicy: undefined,
      environment: {},
    });

    expect(configured.map(({ name }) => name)).toEqual(
      analyzersOf(analyzers).map(({ name }) => name),
    );
  });
});
