import { describe, expect, it } from 'vitest';
import { isAnalyzerHost } from './analyzer-host-process.mts';

describe('a process that runs one analyzer after another', () => {
  it.each([
    ['/repo/core/diff/execution/processes/analyzer-host.mts', true],
    ['/repo/core/diff/execution/processes/analyzer-host.mjs', true],
    ['/repo/languages/typescript/adapters/static-checks-runner.mts', false],
    ['', false],
  ])('is told by its entry script: %s', (entry, expected) => {
    expect(isAnalyzerHost(entry)).toBe(expected);
  });

  it('is not the process that runs the tests', () => {
    expect(isAnalyzerHost()).toBe(false);
  });
});
