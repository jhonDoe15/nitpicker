import { describe, expect, it } from 'vitest';
import { thresholdDefaults } from './base-config-views.mts';

describe('the default thresholds', () => {
  it('take the folder depth of TypeScript for a preset without one of its own', () => {
    expect(thresholdDefaults('rust')).toEqual(thresholdDefaults('typescript'));
  });
});
