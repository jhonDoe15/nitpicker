import { describe, expect, it } from 'vitest';
import { levelArguments, levelOf } from './spotbugs-level.mts';

describe('levelOf', () => {
  it.each([
    [{ release: '17', source: '21' }, ['--release', '17']],
    [{ projectArguments: ['--release', '17'], source: '21' }, ['--release', '17']],
    [{ projectArguments: ['--release=11'], source: '21' }, ['--release', '11']],
    [{ projectArguments: ['-source', '8'], source: '21' }, ['--source', '8']],
    [{ projectArguments: ['-parameters'], source: '21' }, ['--source', '21']],
    [{}, []],
  ])('gives the engine the Java version javac compiles %j for', (plan, given) => {
    expect(levelArguments(levelOf(plan))).toStrictEqual(given);
  });
});
