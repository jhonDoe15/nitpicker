import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { committedTooling, trackedText } from './known-files.mts';

const project = useTempProjects('nitpicker-known-');

describe('known files', () => {
  it('takes local package files as tooling and passes over other dependency values', () => {
    const manifest = { dependencies: { local: 'file:vendor/a.tgz', odd: 1, other: '1.0.0' } };
    const root = project({ 'package.json': JSON.stringify(manifest) });
    const isTooling = committedTooling(root, ['package.json']);

    expect(['vendor/a.tgz', '1.0.0'].map(isTooling)).toEqual([true, false]);
  });

  it('reads no text outside the project', () => {
    const root = project({ 'a.txt': 'a' });

    expect([trackedText(root, 'a.txt'), trackedText(root, '../a.txt')]).toEqual(['a', '']);
  });
});
