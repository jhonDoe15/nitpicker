import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { requestsProjects, singleMode } from './single-mode.mts';
import { monorepoCli } from './test-support/monorepo-cli.mts';

const git = useGitFixtures();

describe('a run of one project', () => {
  it('asks for no projects and has nothing to say without a list of others', () => {
    const root = git.temporaryRoot('nitpicker-single-');
    const written: string[] = [];
    const cli = monorepoCli({ outputRoot: 'out' }, { write: (text) => written.push(text) });

    expect([requestsProjects(cli), singleMode({ files: [] }, cli, root), written]).toEqual([
      false,
      { extraCli: {} },
      [],
    ]);
  });
});
