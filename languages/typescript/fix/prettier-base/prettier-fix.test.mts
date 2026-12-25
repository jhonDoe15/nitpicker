import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { parseResults, prettierCheck, prettierFixStep } from '../prettier-fix.mts';
import { directWriter } from '../../../../core/fix/engine/writer.mts';

const { temporaryRoot } = useGitFixtures();

describe('prettierCheck', () => {
  it('needs the prettier-format check', () => {
    expect(() => prettierCheck([])).toThrow(new Error('The prettier-format check is not defined'));
  });

  it('reads an empty config path from a check that names none', () => {
    const check = {
      name: 'prettier-format',
      exclusions: [],
      shardWeight: 1,
      configurationFiles: [],
      ignoreRelativePath: '.ignore',
    };

    expect(prettierCheck([check])).toEqual({ config: '', ignore: '.ignore' });
  });
});

describe('parseResults', () => {
  it('rejects a report with another number of files than were sent', () => {
    expect(() => parseResults('{"path":"a.ts"}\n', 2)).toThrow(
      new Error('Prettier returned an unexpected report: {"path":"a.ts"}\n'),
    );
  });
});

describe('prettierFixStep', () => {
  it('formats a file that names no base path', () => {
    const root = temporaryRoot('nitpicker-prettier-fix-');
    writeFileSync(path.join(root, 'a.ts'), 'a  =  1\n');
    const step = prettierFixStep(
      {
        projectRoot: root,
        repositoryRoot: root,
        allFiles: true,
        writer: directWriter(root),
        policyEnvironment: {},
        executeFixCommand: () => ({
          status: 0,
          stdout: '{"path":"a.ts","formatted":"a = 1;\\n"}\n',
          stderr: '',
        }),
      },
      [{ path: 'a.ts' }],
      undefined,
    );

    expect(step).toEqual({ toolErrors: [], notes: ['prettier rewrote a.ts'] });
  });
});
