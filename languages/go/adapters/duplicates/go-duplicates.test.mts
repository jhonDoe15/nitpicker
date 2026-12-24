import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { createGoContext } from '../go-steps.mts';
import { duplicates, readGoDuplicateFindings } from './go-duplicates.mts';

const { temporaryRoot } = useGitFixtures();

describe('Go duplicates', () => {
  it('compares the sources of a module', () => {
    const root = temporaryRoot('go-duplicates-');
    writeFileSync(path.join(root, 'a.go'), 'package a\n');
    writeFileSync(path.join(root, 'inspect.json'), JSON.stringify({ files: [{ path: 'a.go' }] }));
    duplicates(createGoContext({ projectRoot: root, reportRoot: root, environment: {} }));
    expect(readGoDuplicateFindings(root, root)).toEqual([]);
  });

  it('compares nothing in a module that only has tests', () => {
    const root = temporaryRoot('go-duplicates-');
    writeFileSync(
      path.join(root, 'inspect.json'),
      JSON.stringify({ files: [{ path: 'a_test.go', test: true }] }),
    );
    duplicates(createGoContext({ projectRoot: root, reportRoot: root, environment: {} }));
    expect(readGoDuplicateFindings(root, root)).toEqual([]);
  });
});
