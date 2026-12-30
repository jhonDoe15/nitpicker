import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fixtureGit, useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import { stagedCapture } from './capture-index.mts';

const { createGitRepository } = useGitFixtures();
const NO_FILE_NAME = 'index\0';

describe('the staged run of an index git cannot be started with', () => {
  const run = (indexFile: string | undefined) => {
    const { root } = createGitRepository({ 'a.txt': 'a\n' });
    const staged = { options: { staged: true }, indexFile, stderr: { write: () => true } };
    return { root, capture: stagedCapture(staged, root) };
  };

  it('fails with the error of the process when the staged configuration is compared', () => {
    expect(() => run(NO_FILE_NAME)).toThrow('without null bytes');
  });

  it('says so when the repository is gone by the time the index is read', () => {
    const { root, capture } = run(undefined);

    expect(() => capture?.(`${root}-gone`, 'HEAD')).toThrow(
      expect.objectContaining({ code: 'ENOENT' }),
    );
  });
});

describe('the staged run of a repository whose index another process has locked', () => {
  it.each([undefined, '.git/index'])('reads the staged files of index %s', (indexFile) => {
    const { root } = createGitRepository({ 'a.txt': 'a\n' });
    writeFileSync(path.join(root, 'a.txt'), 'staged\n');
    fixtureGit(root, ['add', '--all']);
    writeFileSync(path.join(root, 'a.txt'), 'not staged\n');
    const staged = { options: { staged: true }, indexFile, stderr: { write: () => true } };
    writeFileSync(path.join(root, '.git', 'index.lock'), '');

    const captured = stagedCapture(staged, root)?.(root, 'HEAD');

    expect(fixtureGit(root, ['show', `${String(captured)}:a.txt`])).toBe('staged\n');
  });
});
