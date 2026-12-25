import {
  fixtureGit,
  useGitFixtures,
} from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { resolveHeadPolicy } from '../../preset/head-policy.mts';
import { resolveLayoutFor } from '../../preset/layout.mts';
import type { FixOptions } from '../../../../core/fix/run-fix.mts';
import type { FixInvocation } from '../../../../core/fix/typed/fix-types.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';

type Files = Readonly<Record<string, string>>;

type GitRepository = ReturnType<ReturnType<typeof useGitFixtures>['createGitRepository']>;

export { fixtureGit, useGitFixtures, writeFiles };

export { resolveHeadPolicy, resolveLayoutFor };

export function operationOf(invocation: FixInvocation): string {
  return textOf(fieldOf(invocation, 'operation'));
}

export function fixOptions(
  repositoryRoot: string,
  overrides: Partial<FixOptions> = {},
): FixOptions {
  return {
    repositoryRoot,
    projectRoot: repositoryRoot,
    baseRef: 'base',
    executeFixCommand: undefined,
    headPolicy: undefined,
    config: undefined,
    scope: undefined,
    environment: {},
    spawnEnvironment: undefined,
    dryRun: false,
    selectedRules: undefined,
    allFiles: false,
    recipes: undefined,
    analyzeFixes: undefined,
    verifyMode: 'narrow',
    ...overrides,
  };
}

export function topicRepository(
  createGitRepository: ReturnType<typeof useGitFixtures>['createGitRepository'],
  committed: Files,
  changed: Files,
): GitRepository {
  const repository = createGitRepository(committed, { baseRef: 'base' });
  fixtureGit(repository.root, ['checkout', '-q', '-b', 'topic']);
  writeFiles(repository.root, changed);
  return repository;
}
