import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../diff/git/test-support/git-repository.mts';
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
