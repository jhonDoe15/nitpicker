import { describe, expect, it } from 'vitest';
import { spotbugsFilter } from './spotbugs-filter.mts';

describe('spotbugsFilter', () => {
  it('names the file and an empty text when the filter has no path and no text', () => {
    expect(() => spotbugsFilter({ file: 'build.gradle', setting: 'excludeFilter' }, '/p')).toThrow(
      /^Could not resolve the SpotBugs exclude filter in build\.gradle \(\): name a file inside the project/u,
    );
  });
});
