import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { labelledLines, settledOf } from './launch.mts';

const git = useGitFixtures();

function resultFile(text: string | undefined): string {
  const file = path.join(git.temporaryRoot('nitpicker-launch-'), 'result.json');
  if (text !== undefined) {
    writeFileSync(file, text);
  }
  return file;
}

describe('the progress of one project run', () => {
  it('labels whole lines and keeps a partial one until the run ends', () => {
    const written: string[] = [];
    const lines = labelledLines('web', { write: (text) => written.push(text) });

    lines.write(Buffer.from('nitpicker: started\nsecond li'));
    lines.write(Buffer.from('ne\nlast'));
    lines.flush();
    lines.flush();

    expect(written).toEqual([
      'nitpicker: [web] started\n',
      'nitpicker: [web] second line\n',
      'nitpicker: [web] last\n',
    ]);
  });
});

describe('how a project run settled', () => {
  it('reads the exit code and the error of the result', () => {
    expect(
      ['{"exitCode":1}', '{"error":"boom","exitCode":0}', '{}'].map((text) =>
        settledOf(resultFile(text), 'exit 0'),
      ),
    ).toEqual([{ exitCode: 1 }, { exitCode: 2, error: 'boom' }, { exitCode: 2 }]);
  });

  it('fails a run that left no result', () => {
    expect(settledOf(resultFile(undefined), 'SIGKILL')).toEqual({
      exitCode: 2,
      error: 'the project run stopped with SIGKILL before it finished',
    });
  });

  it('fails a run that left a result that is not JSON', () => {
    let reason = '';
    try {
      JSON.parse('{');
    } catch (error) {
      reason = String(error).replace('SyntaxError: ', '');
    }

    expect(settledOf(resultFile('{'), 'exit 1')).toEqual({
      exitCode: 2,
      error: `the project run stopped with exit 1 and left an unreadable result: ${reason}`,
    });
  });
});
