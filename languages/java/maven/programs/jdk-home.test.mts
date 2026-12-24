import { describe, expect, it } from 'vitest';
import { jdkHome } from './jdk-home.mts';

describe('jdkHome', () => {
  it('is empty when neither JAVA_HOME nor the PATH holds a java', () => {
    expect(jdkHome({ JAVA_HOME: '/nitpicker-absent-jdk', PATH: '/nitpicker-absent-bin' })).toBe('');
    expect(jdkHome({})).toBe('');
  });
});
