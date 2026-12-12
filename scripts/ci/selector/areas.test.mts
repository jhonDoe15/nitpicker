import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  REPOSITORY,
  parseAreas,
  repositoryPath,
  validateReviews,
  validateRules,
} from './areas.mts';

const EMPTY = { runAll: [], runAllRoots: [], setupFiles: {}, rules: [] };

describe('repositoryPath', () => {
  it('resolves a repository file and refuses a path that leaves the repository', () => {
    expect(repositoryPath('core/a.mts')).toBe(path.join(REPOSITORY, 'core/a.mts'));
    expect(() => repositoryPath('../outside.mts')).toThrow(
      new Error('../outside.mts is outside the repository'),
    );
  });
});

describe('parseAreas', () => {
  it('leaves out the computed imports when the file reviews none', () => {
    expect(parseAreas(EMPTY)).toEqual(EMPTY);
  });

  it('refuses a suite that is no language and a review of an unknown kind', () => {
    expect(() => parseAreas({ ...EMPTY, setupFiles: { 'scripts/setup.mts': ['swift'] } })).toThrow(
      new Error('scripts/ci/test-areas.json: swift is not a language'),
    );
    expect(() =>
      parseAreas({
        ...EMPTY,
        computedImports: [
          { file: 'core/a.mts', kind: 'magic', calls: ['require(name)'], reason: 'r' },
        ],
      }),
    ).toThrow(new Error('scripts/ci/test-areas.json: magic is not a computed import review kind'));
  });
});

describe('validateRules and validateReviews', () => {
  it('refuse a rule with two kinds and a repository loader that lists no loads', () => {
    expect(() => {
      validateRules([{ id: 'two', paths: ['docs/**'], none: true, suite: 'java', reason: 'r' }]);
    }).toThrow(
      new Error('rule two needs paths, a reason and exactly one of tests, suite, workflow, none'),
    );
    expect(() => {
      validateReviews([
        { file: 'core/a.mts', kind: 'repo-files', calls: ['require(name)'], reason: 'r' },
      ]);
    }).toThrow(
      new Error(
        'the computed import review of core/a.mts needs a known kind, calls, a reason, and loads exactly when it is repo-files',
      ),
    );
  });
});
