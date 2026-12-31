import { describe, expect, it } from 'vitest';
import type { EngineRun } from '../../engine/engine-run.mts';
import { withEngineNotices } from '../../engine/notices/notice-scope.mts';
import { projectCheckFindings, rulesCheck } from './engine-rule-findings.mts';

const STEP = { step: 'helpers', tool: 'structure', label: 'the check', unchecked: 'nothing' };

function failedWith(cause: string) {
  return {
    failures: [
      {
        tool: 'structure',
        rule: 'engine-unavailable',
        path: '.',
        identity: 'engine-unavailable:helpers',
        message:
          `nothing did not run: the engine failed: helpers ended ${cause}. nitpicker does not ` +
          'start the check in their place; install or fix the engine to check them.',
        classification: 'tool-error',
      },
    ],
    runNotes: [],
  };
}

async function notices(ended: EngineRun): Promise<unknown> {
  const request = {
    projectRoot: '.',
    files: ['a.ts'],
    environment: { NITPICKER_ENGINE: process.execPath },
    analyzerName: 'structure',
    exceptions: [],
  };
  const check = rulesCheck(request, {
    ids: [],
    failing: [],
    subjectOf: () => '',
    runs: [{ step: STEP, command: ['helpers'], files: ['a.ts'] }],
  });
  const { failures, runNotes } = await withEngineNotices(async () =>
    projectCheckFindings(request.environment, [check], { run: () => ended }),
  );
  return { failures, runNotes };
}

describe('a project check whose engine run fails', () => {
  it('says what ended the run', async () => {
    const killed = await notices({ status: undefined, stdout: '', stderr: 'killed by SIGKILL\n' });
    expect(killed).toEqual(failedWith('without a status: killed by SIGKILL'));
    const usage = await notices({ status: 2, stdout: '', stderr: 'unknown argument --findings\n' });
    expect(usage).toEqual(failedWith('with status 2: unknown argument --findings'));
  });
});
