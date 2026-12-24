import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fixtureGit, useGitFixtures } from '../../test-support/git-repository.mts';
import { resolveBase } from '../base-ref.mts';

const { createGitRepository } = useGitFixtures();

function repositoryWith(remotes: readonly string[]): string {
  const { root } = createGitRepository({}, { prefix: 'nitpicker-nearest-base-' });
  for (const remote of remotes) {
    fixtureGit(root, ['remote', 'add', remote, path.join(root, `${remote}.git`)]);
  }
  return root;
}

function commit(root: string, message: string): void {
  fixtureGit(root, ['commit', '--allow-empty', '-m', message]);
}

function setRemoteBranch(root: string, name: string): void {
  fixtureGit(root, ['update-ref', `refs/remotes/${name}`, 'HEAD']);
}

function setRemoteDefault(root: string, remote: string): void {
  setRemoteBranch(root, `${remote}/main`);
  fixtureGit(root, ['symbolic-ref', `refs/remotes/${remote}/HEAD`, `refs/remotes/${remote}/main`]);
}

function startFeature(root: string, options: readonly string[] = []): void {
  fixtureGit(root, ['checkout', '-q', '-b', 'feature', ...options]);
  commit(root, 'feature');
}

function chosenBase(root: string) {
  return resolveBase({ repositoryRoot: root, environment: {}, staged: false });
}

describe('candidates at the same distance from the branch', () => {
  it('go to the remote default before integration and the upstream', () => {
    const root = repositoryWith(['origin']);
    setRemoteDefault(root, 'origin');
    setRemoteBranch(root, 'origin/integration');
    setRemoteBranch(root, 'origin/release');
    startFeature(root, ['--track', 'origin/release']);

    expect(chosenBase(root)).toEqual({ baseRef: 'origin/main', source: 'remote-head' });
  });

  it('go to integration before the upstream when the remote default is farther', () => {
    const root = repositoryWith(['origin']);
    setRemoteDefault(root, 'origin');
    commit(root, 'integration');
    setRemoteBranch(root, 'origin/integration');
    setRemoteBranch(root, 'origin/release');
    startFeature(root, ['--track', 'origin/release']);

    expect(chosenBase(root)).toEqual({ baseRef: 'origin/integration', source: 'integration' });
  });
});

describe('a clone of a fork with an upstream remote', () => {
  it('takes integration from the upstream remote, not from the fork', () => {
    const root = repositoryWith(['origin', 'upstream']);
    setRemoteDefault(root, 'upstream');
    commit(root, 'integration');
    setRemoteBranch(root, 'upstream/integration');
    commit(root, 'nearer in the fork');
    setRemoteBranch(root, 'origin/integration');
    startFeature(root);

    expect(chosenBase(root)).toEqual({ baseRef: 'upstream/integration', source: 'integration' });
  });

  it('does not use the integration branch of the fork when the upstream remote has none', () => {
    const root = repositoryWith(['origin', 'upstream']);
    setRemoteDefault(root, 'upstream');
    commit(root, 'integration');
    setRemoteBranch(root, 'origin/integration');
    startFeature(root);

    expect(chosenBase(root)).toEqual({ baseRef: 'upstream/main', source: 'remote-head' });
  });
});
