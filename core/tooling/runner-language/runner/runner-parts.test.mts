import { describe, expect, it } from 'vitest';
import { splitRunnerOptions } from './runner-parts.mts';

describe('splitRunnerOptions', () => {
  it('pairs each own option with the value after it and keeps the rest shared', () => {
    const { own, shared } = splitRunnerOptions(
      ['--snapshot', 'base', '--exclude', 'dist', '--mutation', 'off'],
      ['--snapshot', '--mutation'],
    );

    expect([...own]).toEqual([
      ['--snapshot', 'base'],
      ['--mutation', 'off'],
    ]);
    expect(shared).toEqual(['--exclude', 'dist']);
  });

  it('gives an own option with no value after it an undefined value', () => {
    const { own, shared } = splitRunnerOptions(['--exclude', 'dist', '--snapshot'], ['--snapshot']);

    expect([...own]).toEqual([['--snapshot', undefined]]);
    expect(shared).toEqual(['--exclude', 'dist']);
  });
});
