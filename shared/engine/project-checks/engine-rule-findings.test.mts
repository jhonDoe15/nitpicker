import { describe, expect, it } from 'vitest';
import type { EngineRun } from '../engine-run.mts';
import { withEngineNotices } from '../notices/notice-scope.mts';
import { engineRuleFindings } from './engine-rule-findings.mts';

const STEP = { step: 'helpers', tool: 'structure', label: 'the check', unchecked: 'nothing' };

async function notices(ended: EngineRun): Promise<string> {
  const request = {
    projectRoot: '.',
    files: ['a.ts'],
    environment: { NITPICKER_ENGINE: process.execPath },
    analyzerName: 'structure',
    exceptions: [],
  };
  const check = {
    ids: [],
    subjectOf: () => '',
    runs: [{ step: STEP, command: ['helpers'], files: ['a.ts'] }],
  };
  const { failures, runNotes } = await withEngineNotices(async () =>
    engineRuleFindings(request, check, { run: () => ended }),
  );
  return JSON.stringify([failures, runNotes]);
}

describe('a project check whose engine run fails', () => {
  it('says what ended the run', async () => {
    const killed = await notices({ status: undefined, stdout: '', stderr: 'killed by SIGKILL\n' });
    expect(killed).toContain('killed by SIGKILL');
    const usage = await notices({ status: 2, stdout: '', stderr: 'unknown argument --findings\n' });
    expect(usage).toContain('ended with status 2: unknown argument --findings');
  });
});
