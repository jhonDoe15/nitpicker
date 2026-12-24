import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { temporaryTrees } from '../../test-support/temporary-trees.mts';
import { jdkHome } from './jdk-home.mts';

const trees = temporaryTrees('nitpicker-jdk-home-');

afterEach(() => {
  trees.cleanup();
});

describe('jdkHome', () => {
  it('is the folder two above the java the PATH finds', () => {
    const home = trees.tree({ 'bin/java': '' });

    expect(jdkHome({ Path: path.join(home, 'bin') })).toBe(home);
  });

  it('is empty when neither JAVA_HOME nor the PATH holds a java', () => {
    expect(jdkHome({ JAVA_HOME: '/nitpicker-absent-jdk', PATH: '/nitpicker-absent-bin' })).toBe('');
    expect(jdkHome({})).toBe('');
  });
});
