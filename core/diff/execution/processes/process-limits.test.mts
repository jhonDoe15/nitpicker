import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { executeAnalyzerTask } from '../process.mts';
import { task } from '../test-support/analyzer-task.mts';

function scripted(name: string, script: string, command = process.execPath) {
  const base = task(name);
  return {
    ...base,
    timeoutMs: 60_000,
    invocation: { ...base.invocation, command, args: ['-e', script] },
  };
}

const HEAP_REPORT =
  "process.stdout.write(JSON.stringify({findings:[{tool:'probe',rule:'r',path:'a',identity:'i'," +
  "message:process.env.NODE_OPTIONS ?? 'unset',classification:'enforceable'}]}))";

describe('analyzer process limits', () => {
  it('leaves the heap of a command other than this Node executable alone', async () => {
    const report = await executeAnalyzerTask(scripted('probe', HEAP_REPORT, 'node'), {
      environment: { PATH: process.env['PATH'] },
    });

    expect(report.findings.map((finding) => fieldOf(finding, 'message'))).toEqual(['unset']);
  });

  it('stops an analyzer that keeps writing to stderr past the output limit', async () => {
    const flood =
      "const chunk = Buffer.alloc(1024 * 1024, 120); for (;;) require('node:fs').writeSync(2, chunk);";

    await expect(executeAnalyzerTask(scripted('noisy', flood))).rejects.toThrow(
      'noisy exceeded the analyzer output limit',
    );
  });

  it('fails an analyzer whose command cannot be started', async () => {
    await expect(
      executeAnalyzerTask(scripted('absent', '', 'nitpicker-no-such-command')),
    ).rejects.toThrow('spawn nitpicker-no-such-command ENOENT');
  });
});
