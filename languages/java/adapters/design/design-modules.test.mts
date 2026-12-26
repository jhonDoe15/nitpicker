import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { mavenDesignModules } from './design-modules.mts';

const trees = scratchTrees('nitpicker-design-modules-');

describe('the Maven modules the design rules read', () => {
  it('name the root module by a dot when its manifest is missing', () => {
    const root = trees({});

    expect(() => mavenDesignModules(root, [root], 'target/nitpicker')).toThrow(
      new Error('The design rules found no manifest.json for the Maven module .'),
    );
  });
});
